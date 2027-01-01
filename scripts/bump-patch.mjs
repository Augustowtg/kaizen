// Sobe o patch da versão do app e passa o Unreleased do CHANGELOG para essa versão.
// Uso: node scripts/bump-patch.mjs
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const raiz = new URL("../", import.meta.url);
const ler = (arquivo) => readFileSync(new URL(arquivo, raiz), "utf8");
const gravar = (arquivo, texto) => writeFileSync(new URL(arquivo, raiz), texto);
const falhar = (motivo) => {
  console.error(motivo);
  process.exit(1);
};

const atual = JSON.parse(ler("package.json")).version;
if (!/^\d+\.\d+\.\d+$/.test(atual ?? "")) falhar(`Versão inválida em package.json: "${atual ?? ""}".`);
const [maior, menor, patch] = atual.split(".").map(Number);
const nova = `${maior}.${menor}.${patch + 1}`;

const lock = JSON.parse(ler("package-lock.json"));
const cargoToml = [
  "src-tauri/Cargo.toml",
  "crates/base/Cargo.toml",
  "crates/cli/Cargo.toml",
  "crates/agente/Cargo.toml",
  "crates/engine/Cargo.toml",
  "crates/api/Cargo.toml",
  "crates/kaizen/Cargo.toml",
];
const versoes = {
  "package.json": JSON.parse(ler("package.json")).version,
  "package-lock.json": lock.version,
  "package-lock.json packages": lock.packages?.[""]?.version,
  "src-tauri/tauri.conf.json": JSON.parse(ler("src-tauri/tauri.conf.json")).version,
};
for (const arquivo of cargoToml) {
  versoes[arquivo] = ler(arquivo).match(/^\[package\][^[]*?^version = "([^"]+)"/m)?.[1];
}
const lockCargo = ler("Cargo.lock");
for (const nome of ["terra", "terra-agente", "terra-api", "terra-base", "terra-cli", "terra-engine", "kaizen"]) {
  versoes[`Cargo.lock ${nome}`] = lockCargo.match(new RegExp(`^name = "${nome}"\\nversion = "([^"]+)"`, "m"))?.[1];
}
const diferentes = Object.entries(versoes).filter(([, v]) => v !== atual);
if (diferentes.length) {
  falhar(`A versão ${atual} não está igual em todos os arquivos:\n` + diferentes.map(([a, v]) => `  ${a}: ${v}`).join("\n"));
}

const pkg = JSON.parse(ler("package.json"));
pkg.version = nova;
gravar("package.json", JSON.stringify(pkg, null, 2) + "\n");

lock.version = nova;
lock.packages[""].version = nova;
gravar("package-lock.json", JSON.stringify(lock, null, 2) + "\n");

const tauriTexto = ler("src-tauri/tauri.conf.json");
const tauriAtualizado = tauriTexto.replace(/("version"\s*:\s*")[^"]+(")/, `$1${nova}$2`);
if (tauriAtualizado === tauriTexto) falhar("Não achei a versão em src-tauri/tauri.conf.json.");
gravar("src-tauri/tauri.conf.json", tauriAtualizado);

for (const arquivo of cargoToml) {
  const texto = ler(arquivo);
  const atualizado = texto.replace(/^(\[package\][^[]*?^version = ")[^"]+(")/m, `$1${nova}$2`);
  if (atualizado === texto) falhar(`Não achei a versão do pacote em ${arquivo}.`);
  gravar(arquivo, atualizado);
}

let cargoLock = lockCargo;
for (const nome of ["terra", "terra-agente", "terra-api", "terra-base", "terra-cli", "terra-engine", "kaizen"]) {
  const antes = cargoLock;
  cargoLock = cargoLock.replace(new RegExp(`^(name = "${nome}"\\nversion = ")[^"]+(")`, "m"), `$1${nova}$2`);
  if (cargoLock === antes) falhar(`Não achei ${nome} no Cargo.lock.`);
}
gravar("Cargo.lock", cargoLock);

function arquivosDeFonte(dir, acc = []) {
  for (const item of readdirSync(new URL(dir, raiz), { withFileTypes: true })) {
    const caminho = join(dir, item.name).replaceAll("\\", "/");
    if (item.isDirectory()) {
      if (item.name === "target" || item.name === "node_modules") continue;
      arquivosDeFonte(`${caminho}/`, acc);
      continue;
    }
    if (/\.(rs|ts|tsx|js|mjs)$/.test(item.name)) acc.push(caminho);
  }
  return acc;
}

const testeVersao = "crates/kaizen/src/lib.rs";
const testeTexto = ler(testeVersao);
const testeAtualizado = testeTexto.replaceAll(`assert_eq!(VERSION, "${atual}")`, `assert_eq!(VERSION, "${nova}")`);
if (testeAtualizado !== testeTexto) gravar(testeVersao, testeAtualizado);

const sobras = [];
for (const arquivo of [...arquivosDeFonte("crates/"), ...arquivosDeFonte("src/"), ...arquivosDeFonte("src-tauri/"), ...arquivosDeFonte("scripts/")]) {
  const texto = ler(arquivo);
  if (texto.includes(`"${atual}"`) || texto.includes(`'${atual}'`)) sobras.push(arquivo);
}
if (sobras.length) {
  falhar(`A versão ${atual} continua fixa em:\n` + sobras.map((a) => `  ${a}`).join("\n"));
}

const data = new Intl.DateTimeFormat("en-CA", {
  timeZone: "America/Sao_Paulo",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
}).format(new Date());

const changelog = ler("CHANGELOG.md").replace(/\r\n/g, "\n");
const partes = changelog.split(/^(?=## \[)/m);
const indice = partes.findIndex((s) => s.startsWith("## [Unreleased]"));
if (indice < 0) falhar("O CHANGELOG.md não tem a seção Unreleased.");
const corpo = partes[indice].slice(partes[indice].indexOf("\n") + 1).trim();
const notas = corpo || "Atualização da main.";
partes[indice] = "## [Unreleased]\n\n";
partes.splice(indice + 1, 0, `## [${nova}] - ${data}\n\n${notas}\n\n`);
gravar("CHANGELOG.md", partes.join(""));

console.log(nova);
