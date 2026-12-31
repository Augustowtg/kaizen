/**
 * A cota de cada provedor, uma só para a tela toda: a barra acima de Config e a aba Uso mostram o mesmo valor.
 * Primeiro vem a salva no banco; a consulta à CLI (que salva) atualiza em seguida. Falha não apaga o valor.
 */
import { onAgentStatus } from "../../cli/api";
import { onUsageChanged, usage, type QuotaWindow } from "./api";
import { errorText } from "../../shared/format";

export interface Quota {
  /** `null` = nada salvo nem consultado ainda. */
  windows: QuotaWindow[] | null;
  /** Quando o valor mostrado foi consultado (ISO 8601). */
  updatedAt: string | null;
  loading: boolean;
  /** A última consulta falhou: `windows` é o valor anterior. */
  error: string | null;
}

/** A cota não muda só pelo Terra: consulta de novo de tempos em tempos. */
const REFRESH_MS = 5 * 60_000;
/** Os tokens chegam várias vezes por execução: a consulta que eles pedem respeita este intervalo. */
const EVENT_GAP_MS = 20_000;

const EMPTY: Quota = { windows: null, updatedAt: null, loading: false, error: null };

interface Entry {
  quota: Quota;
  /** Há uma consulta em andamento: cada uma abre um processo da CLI. */
  running: boolean;
  /** Pediram outra durante a consulta: o que ela trouxer pode já estar velho. */
  again: boolean;
  started: number;
  timer?: number;
}

const entries = new Map<string, Entry>();
const listeners = new Set<() => void>();
let watching = false;

function set(entry: Entry, patch: Partial<Quota>) {
  entry.quota = { ...entry.quota, ...patch };
  listeners.forEach((l) => l());
}

const sorted = (w: QuotaWindow[]) => [...w].sort((a, b) => a.minutes - b.minutes || a.remaining - b.remaining);

/** Consulta a CLI agora. Com uma consulta em andamento, faz mais uma quando ela terminar. */
export function refreshQuota(provider: string) {
  const entry = entryOf(provider);
  window.clearTimeout(entry.timer);
  entry.timer = undefined;
  if (entry.running) {
    entry.again = true;
    return;
  }
  entry.running = true;
  entry.started = Date.now();
  set(entry, { loading: true });
  usage
    .quota(provider)
    .then((w) => set(entry, { windows: sorted(w), updatedAt: new Date().toISOString(), error: null }))
    .catch((e) => set(entry, { error: errorText(e) }))
    .finally(() => {
      entry.running = false;
      if (entry.again) {
        entry.again = false;
        refreshQuota(provider);
      } else set(entry, { loading: false });
    });
}

/** Consulta sem passar de uma a cada `EVENT_GAP_MS`; o último pedido sempre é atendido. */
function refreshSoon(provider: string) {
  const entry = entryOf(provider);
  if (entry.timer !== undefined) return;
  const wait = entry.started + EVENT_GAP_MS - Date.now();
  if (wait <= 0) refreshQuota(provider);
  else entry.timer = window.setTimeout(() => refreshQuota(provider), wait);
}

function entryOf(provider: string): Entry {
  const found = entries.get(provider);
  if (found) return found;
  const entry: Entry = { quota: EMPTY, running: false, again: false, started: 0 };
  entries.set(provider, entry);
  usage
    .savedQuota(provider)
    .then((saved) => {
      // A consulta pode ter respondido antes: ela vale mais que o salvo.
      if (saved && !entry.quota.windows) set(entry, { windows: sorted(saved.windows), updatedAt: saved.updatedAt });
    })
    .catch((e) => console.error("terra: falha ao ler a cota salva", errorText(e)));
  return entry;
}

/** Os eventos que mudam a cota, escutados uma vez só. */
function watch() {
  if (watching) return;
  watching = true;
  const all = (refresh: (p: string) => void) => () => [...entries.keys()].forEach(refresh);
  // Uma execução terminou (agente, Divisor ou tarefa; também parada ou com erro).
  void onAgentStatus((s) => !s.running && all(refreshQuota)());
  void onUsageChanged(all(refreshSoon));
  window.setInterval(all(refreshQuota), REFRESH_MS);
}

export function subscribeQuota(listener: () => void): () => void {
  watch();
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const quotaOf = (provider: string | undefined): Quota => (provider ? entryOf(provider).quota : EMPTY);
