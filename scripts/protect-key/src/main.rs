//! Met un mot de passe sur la clé qui signe les mises à jour.
//! La paire de clés ne change pas : les versions déjà installées restent à jour.

use base64::{engine::general_purpose::STANDARD, Engine};
use minisign::{KeyPair, SecretKey, SecretKeyBox};
use std::{error::Error, fs, path::PathBuf};

/// Partie chiffrée à la fin d'une clé minisign : identifiant (8), clé (64), contrôle (32).
const SECRET: usize = 104;

/// La clé telle que Tauri l'enregistre (base64 d'un texte minisign), ouverte avec `password`.
fn open(file: &str, password: &str) -> Result<SecretKey, Box<dyn Error>> {
    let text = String::from_utf8(STANDARD.decode(file.trim())?)?;
    Ok(SecretKeyBox::from_string(&text)?.into_secret_key(Some(password.into()))?)
}

/// La même clé, chiffrée avec `password`.
/// La bibliothèque chiffre par OU exclusif : une clé jetable protégée par ce mot de passe
/// donne le masque à appliquer, avec son sel et ses réglages.
fn protect(plain: &SecretKey, password: &str) -> Result<String, Box<dyn Error>> {
    let sealed = KeyPair::generate_encrypted_keypair(Some(password.into()))?.sk;
    let opened = sealed.to_box(None)?.into_secret_key(Some(password.into()))?;
    let (sealed, opened, mut bytes) = (sealed.to_bytes(), opened.to_bytes(), plain.to_bytes());
    let start = bytes.len() - SECRET;
    // En-tête (algorithmes, sel, coût) de la clé jetable, secret de la vraie clé.
    bytes[..start].copy_from_slice(&sealed[..start]);
    for i in start..bytes.len() {
        bytes[i] ^= sealed[i] ^ opened[i];
    }
    let text = format!(
        "untrusted comment: rsign encrypted secret key\n{}\n",
        STANDARD.encode(bytes)
    );
    let file = STANDARD.encode(text);
    // Rien n'est écrit sans avoir relu la clé avec le nouveau mot de passe.
    if open(&file, password)? != *plain {
        return Err("La clé relue diffère de l'originale.".into());
    }
    Ok(file)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Échec, la clé n'a pas été modifiée : {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(std::env::var("USERPROFILE")?).join(".airplayreceiver/updater.key");
    let plain = open(&fs::read_to_string(&path)?, "")
        .map_err(|_| "cette clé a déjà un mot de passe, ou le fichier est illisible")?;

    println!("Avant de continuer, copiez {} sur une clé USB.", path.display());
    println!("Mot de passe oublié = plus de mise à jour possible pour les versions installées.\n");
    let password = rpassword::prompt_password("Nouveau mot de passe (12 caractères au moins) : ")?;
    if password.chars().count() < 12 {
        return Err("mot de passe trop court".into());
    }
    if password != rpassword::prompt_password("Le même, encore une fois : ")? {
        return Err("les deux saisies diffèrent".into());
    }

    let new = path.with_extension("key.new");
    fs::write(&new, protect(&plain, &password)?)?;
    fs::rename(&new, &path)?;
    println!("Fait. release.ps1 demandera ce mot de passe à chaque publication.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lancé sur une clé de test créée par `cargo tauri signer generate` (dossier dans TEST_DIR).
    #[test]
    #[ignore]
    fn protects_a_tauri_test_key() {
        let dir = PathBuf::from(std::env::var("TEST_DIR").unwrap());
        let plain = open(&fs::read_to_string(dir.join("test.key")).unwrap(), "").unwrap();
        let file = protect(&plain, "mot-de-passe-de-test").unwrap();
        assert!(open(&file, "").is_err());
        assert!(open(&file, "un autre mot de passe").is_err());
        fs::write(dir.join("protected.key"), file).unwrap();
    }

    /// La signature faite avec la clé protégée est acceptée par l'ancienne clé publique.
    #[test]
    #[ignore]
    fn old_public_key_accepts_the_new_signature() {
        let dir = PathBuf::from(std::env::var("TEST_DIR").unwrap());
        let decode = |name: &str| {
            let file = fs::read_to_string(dir.join(name)).unwrap();
            String::from_utf8(STANDARD.decode(file.trim()).unwrap()).unwrap()
        };
        let public = minisign::PublicKeyBox::from_string(&decode("test.key.pub"))
            .unwrap()
            .into_public_key()
            .unwrap();
        let signature = minisign::SignatureBox::from_string(&decode("data.txt.sig")).unwrap();
        let data = std::io::Cursor::new(fs::read(dir.join("data.txt")).unwrap());
        minisign::verify(&public, &signature, data, true, false, false).unwrap();
    }
}
