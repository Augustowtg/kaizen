// Apaga só as pastas de compilação do Cargo/Tauri. Não mexe em código, git nem
// dados do usuário. Uso:
//   node scripts/clean-target.mjs
//   node scripts/clean-target.mjs --if-bigger-than-gb 3
//   npm run clean:target
import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const raiz = fileURLToPath(new URL("..", import.meta.url));
const pastas = ["target", join("src-tauri", "target")].map((rel) => join(raiz, rel));

function tamanho(dir) {
  if (!existsSync(dir)) return 0;
  const st = statSync(dir);
  if (!st.isDirectory()) return st.size;
  let total = 0;
  for (const nome of readdirSync(dir)) {
    const caminho = join(dir, nome);
    let info;
    try {
      info = statSync(caminho);
    } catch {
      continue;
    }
    total += info.isDirectory() ? tamanho(caminho) : info.size;
  }
  return total;
}

function gb(bytes) {
  return bytes / 1024 ** 3;
}

const args = process.argv.slice(2);
let limiteGb = 0;
const idx = args.indexOf("--if-bigger-than-gb");
if (idx !== -1) {
  limiteGb = Number(args[idx + 1]);
  if (!Number.isFinite(limiteGb) || limiteGb < 0) {
    console.error("Use --if-bigger-than-gb com um número, por exemplo 3.");
    process.exit(1);
  }
}

if (!existsSync(join(raiz, "Cargo.toml")) || !existsSync(join(raiz, "src-tauri"))) {
  console.error("Rode este script na raiz do repositório Terra.");
  process.exit(1);
}

const total = pastas.reduce((soma, pasta) => soma + tamanho(pasta), 0);
const totalGb = gb(total);

if (total === 0) {
  console.log("Nada para limpar: target/ e src-tauri/target/ já estão vazios ou ausentes.");
  process.exit(0);
}

if (limiteGb > 0 && totalGb < limiteGb) {
  console.log(`target ocupa ${totalGb.toFixed(2)} GB, abaixo de ${limiteGb} GB. Nada foi apagado.`);
  process.exit(0);
}

for (const pasta of pastas) {
  if (!existsSync(pasta)) continue;
  rmSync(pasta, { recursive: true, force: true });
  console.log(`Removido ${pasta}`);
}

console.log(
  `Limpeza concluída (${totalGb.toFixed(2)} GB). O próximo cargo build ou npm run tauri build recompila; o código e os dados do app ficam.`,
);
