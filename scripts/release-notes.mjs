// Confere se a tag bate com a versão do app e grava o trecho dela no CHANGELOG.
// Uso: node scripts/release-notes.mjs vX.Y.Z [arquivo de saída]
import { readFileSync, writeFileSync } from "node:fs";

const [tag, saida] = process.argv.slice(2);
const raiz = new URL("../", import.meta.url);
const ler = (arquivo) => readFileSync(new URL(arquivo, raiz), "utf8").replace(/\r\n/g, "\n");
const falhar = (motivo) => {
  console.error(motivo);
  process.exit(1);
};

if (!/^v\d+\.\d+\.\d+$/.test(tag ?? "")) falhar(`Tag inválida: "${tag ?? ""}". Use vX.Y.Z.`);
const versao = tag.slice(1);

const lock = JSON.parse(ler("package-lock.json"));
const versoes = {
  "package.json": JSON.parse(ler("package.json")).version,
  "package-lock.json": lock.packages[""].version,
  "src-tauri/tauri.conf.json": JSON.parse(ler("src-tauri/tauri.conf.json")).version,
  "src-tauri/Cargo.toml": ler("src-tauri/Cargo.toml").match(/^\[package\][^[]*?^version = "([^"]+)"/m)?.[1],
  "src-tauri/Cargo.lock": ler("src-tauri/Cargo.lock").match(/^name = "terra"\nversion = "([^"]+)"/m)?.[1],
};
const diferentes = Object.entries(versoes).filter(([, v]) => v !== versao);
if (diferentes.length) {
  falhar(`A tag ${tag} não bate com a versão do app:\n` + diferentes.map(([a, v]) => `  ${a}: ${v}`).join("\n"));
}

const secoes = ler("CHANGELOG.md").split(/^(?=## \[)/m);
const secao = secoes.find((s) => s.startsWith(`## [${versao}]`));
const notas = secao?.slice(secao.indexOf("\n") + 1).trim();
if (!notas) falhar(`O CHANGELOG.md não tem notas para a versão ${versao}.`);

if (saida) writeFileSync(saida, notas + "\n");
else console.log(notas);
