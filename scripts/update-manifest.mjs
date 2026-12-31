// Grava o latest.json que o app instalado consulta para saber se há versão nova.
// Uso: node scripts/update-manifest.mjs vX.Y.Z <instalador> <notas.md> <saída>
// A assinatura vem de <instalador>.sig, que o build gera com TAURI_SIGNING_PRIVATE_KEY.
import { readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";

const [tag, instalador, notas, saida] = process.argv.slice(2);
if (!saida) {
  console.error("Uso: node scripts/update-manifest.mjs vX.Y.Z <instalador> <notas.md> <saída>");
  process.exit(1);
}
const repo = process.env.GITHUB_REPOSITORY || "Augustowtg/terra-ide";

const manifesto = {
  version: tag.replace(/^v/, ""),
  notes: readFileSync(notas, "utf8").trim(),
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: readFileSync(`${instalador}.sig`, "utf8").trim(),
      url: `https://github.com/${repo}/releases/download/${tag}/${basename(instalador)}`,
    },
  },
};
writeFileSync(saida, JSON.stringify(manifesto, null, 2) + "\n");
