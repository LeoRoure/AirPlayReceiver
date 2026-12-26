// Appliqué avant l'affichage, pour ne pas voir passer le mauvais thème.
const mode = localStorage.getItem("theme");
document.documentElement.dataset.mode = ["system", "light"].includes(mode) ? mode : "dark";
