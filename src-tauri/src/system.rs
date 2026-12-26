//! Contrôles Windows : pare-feu et type de réseau.

use serde::Serialize;
use std::path::Path;
use std::process::Command;

const FIREWALL_RULE: &str = "AirPlay Receiver (UxPlay)";

#[derive(Serialize)]
pub struct Report {
    pub uxplay: Option<String>,
    pub firewall: bool,
    pub public_network: bool,
}

fn hidden(program: &str) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

pub fn check(uxplay: Option<&Path>) -> Report {
    let (public_network, firewall) = network(uxplay);
    Report {
        uxplay: uxplay.map(|p| p.display().to_string()),
        firewall,
        public_network,
    }
}

/// (un réseau est « Public », le pare-feu laisse entrer UxPlay sur tous les réseaux actifs).
/// Compte aussi les règles créées par l'invite de Windows, sous un autre nom que la nôtre.
fn network(uxplay: Option<&Path>) -> (bool, bool) {
    let exe = uxplay.map_or_else(String::new, |p| p.display().to_string().replace('\'', "''"));
    let script = format!(
        "$nets = @(Get-NetConnectionProfile | ForEach-Object {{ \"$($_.NetworkCategory)\" -replace 'DomainAuthenticated','Domain' }}); \
         $rules = @(Get-NetFirewallApplicationFilter -Program '{exe}' -ErrorAction SilentlyContinue | \
         Get-NetFirewallRule | Where-Object {{ $_.Direction -eq 'Inbound' -and $_.Enabled -eq 'True' }}); \
         $ok = $nets.Count -gt 0; foreach ($n in $nets) {{ \
         $actions = @($rules | Where-Object {{ \"$($_.Profile)\" -match \"$n|Any\" }} | ForEach-Object {{ \"$($_.Action)\" }}); \
         if ($actions -notcontains 'Allow' -or $actions -contains 'Block') {{ $ok = $false }} }}; \
         \"public=$($nets -contains 'Public') allowed=$ok\""
    );
    let output = hidden("powershell")
        .args(["-NoProfile", "-EncodedCommand", &encode(&script)])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    (output.contains("public=True"), output.contains("allowed=True"))
}

/// Script au format de `-EncodedCommand`, sans problème de guillemets.
fn encode(script: &str) -> String {
    base64(&script.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>())
}

/// Ouvre un PowerShell administrateur (fenêtre UAC) qui autorise uxplay.exe sur le réseau local.
pub fn add_firewall_rule(uxplay: &Path) -> Result<(), String> {
    let exe = uxplay.display().to_string().replace('\'', "''");
    // Si l'invite Windows a été refusée une fois, sa règle de blocage l'emporte : la désactiver.
    let script = format!(
        "Get-NetFirewallApplicationFilter -Program '{exe}' -ErrorAction SilentlyContinue | \
         Get-NetFirewallRule | Where-Object {{ $_.Direction -eq 'Inbound' -and $_.Action -eq 'Block' }} | \
         Disable-NetFirewallRule; \
         Remove-NetFirewallRule -DisplayName '{FIREWALL_RULE}' -ErrorAction SilentlyContinue; \
         New-NetFirewallRule -DisplayName '{FIREWALL_RULE}' -Direction Inbound -Program '{exe}' \
         -Action Allow -Profile Private,Public -RemoteAddress LocalSubnet -Protocol Any"
    );
    // -EncodedCommand évite tout problème de guillemets à travers Start-Process.
    let encoded = encode(&script);
    let outer = format!(
        "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden \
         -ArgumentList '-NoProfile','-EncodedCommand','{encoded}'"
    );
    let status = hidden("powershell")
        .args(["-NoProfile", "-Command", &outer])
        .status()
        .map_err(|e| e.to_string())?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| "Autorisation administrateur refusée.".to_string())
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_pads_correctly() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }
}
