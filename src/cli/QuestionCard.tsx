import { useState } from "react";
import { Check, CircleHelp, X } from "lucide-react";
import type { AgentEvent } from "./types";

export type QuestionEvent = Extract<AgentEvent, { kind: "question" }>;

interface Answer {
  /** Pergunta de aceitar: true = aceito, false = não aceito. */
  accept: boolean | null;
  reason: string;
  picked: string[];
  otherOn: boolean;
  otherText: string;
}

const EMPTY: Answer = { accept: null, reason: "", picked: [], otherOn: false, otherText: "" };

interface Props {
  questions: QuestionEvent[];
  /** O usuário já respondeu (veio mensagem dele depois das perguntas). */
  answered: boolean;
  /** Dá para enviar agora (o agente não está rodando). */
  canSend: boolean;
  onSubmit?: (text: string) => Promise<void>;
}

/** Perguntas do agente num turno: aceitar/não aceitar e escolhas (uma ou várias, com campo livre). */
export function QuestionCard({ questions, answered, canSend, onSubmit }: Props) {
  const [answers, setAnswers] = useState<Answer[]>(() => questions.map(() => EMPTY));
  const [sending, setSending] = useState(false);
  const all = questions.map((_, i) => answers[i] ?? EMPTY);

  const set = (i: number, patch: Partial<Answer>) =>
    setAnswers((cur) => questions.map((_, j) => (j === i ? { ...(cur[j] ?? EMPTY), ...patch } : (cur[j] ?? EMPTY))));

  const complete = questions.every((q, i) => isComplete(q, all[i]));
  const hasRecommended = questions.some((q) => q.mode === "choice" && q.options.some((o) => o.recommended));

  const useRecommended = () =>
    setAnswers(
      questions.map((q, i) => {
        const a = all[i];
        if (q.mode !== "choice" || isComplete(q, a)) return a;
        const rec = q.options.filter((o) => o.recommended).map((o) => o.label);
        return { ...a, picked: q.multiple ? rec : rec.slice(0, 1), otherOn: false };
      }),
    );

  const submit = async () => {
    if (!complete || !canSend || sending || !onSubmit) return;
    setSending(true);
    try {
      await onSubmit(formatAnswers(questions, all));
    } catch {
      // o erro aparece acima do input
    } finally {
      setSending(false);
    }
  };

  const title = questions.length === 1 ? "O agente tem uma pergunta" : `O agente tem ${questions.length} perguntas`;

  if (answered) {
    return (
      <div className="entry question is-answered">
        <div className="question-head">
          <Check size={14} aria-hidden /> {questions.length === 1 ? "pergunta respondida" : "perguntas respondidas"}
        </div>
        <ol className="question-done">
          {questions.map((q, i) => (
            <li key={i}>{q.question}</li>
          ))}
        </ol>
      </div>
    );
  }

  return (
    <form
      className="entry question"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div className="question-head">
        <CircleHelp size={14} aria-hidden /> {title}
      </div>
      {questions.map((q, i) => (
        <fieldset key={`${q.questionId}-${i}`} className="question-item">
          <legend className="question-text">
            {questions.length > 1 && <span className="question-num">{i + 1}.</span>}
            {q.question}
            {q.mode === "choice" && q.multiple && <span className="question-hint">marque uma ou mais</span>}
          </legend>
          {q.detail && <p className="question-detail">{q.detail}</p>}
          {q.mode === "confirm" ? (
            <Confirm answer={all[i]} onChange={(p) => set(i, p)} />
          ) : (
            <Choice name={`q-${q.questionId}-${i}`} question={q} answer={all[i]} onChange={(p) => set(i, p)} />
          )}
        </fieldset>
      ))}
      <div className="question-actions">
        {hasRecommended && (
          <button type="button" className="btn-ghost" onClick={useRecommended}>
            Usar as recomendadas
          </button>
        )}
        <span className="grow" />
        {!canSend && <span className="question-wait">espere o agente terminar o turno</span>}
        <button type="submit" className="btn-primary" disabled={!complete || !canSend || sending || !onSubmit}>
          {questions.length === 1 ? "Responder" : "Enviar respostas"}
        </button>
      </div>
    </form>
  );
}

function Confirm({ answer, onChange }: { answer: Answer; onChange: (p: Partial<Answer>) => void }) {
  return (
    <>
      <div className="question-confirm" role="group" aria-label="Aceitar ou não aceitar">
        <button
          type="button"
          className={`question-pill is-yes${answer.accept === true ? " is-on" : ""}`}
          aria-pressed={answer.accept === true}
          onClick={() => onChange({ accept: true })}
        >
          <Check size={14} aria-hidden /> Aceitar
        </button>
        <button
          type="button"
          className={`question-pill is-no${answer.accept === false ? " is-on" : ""}`}
          aria-pressed={answer.accept === false}
          onClick={() => onChange({ accept: false })}
        >
          <X size={14} aria-hidden /> Não aceitar
        </button>
      </div>
      {answer.accept === false && (
        <input
          className="question-input"
          placeholder="Por quê? O que fazer no lugar? (opcional)"
          value={answer.reason}
          onChange={(e) => onChange({ reason: e.target.value })}
          autoFocus
        />
      )}
    </>
  );
}

function Choice({
  name,
  question: q,
  answer: a,
  onChange,
}: {
  name: string;
  question: QuestionEvent;
  answer: Answer;
  onChange: (p: Partial<Answer>) => void;
}) {
  const type = q.multiple ? "checkbox" : "radio";
  const toggle = (label: string) => {
    if (!q.multiple) return onChange({ picked: [label], otherOn: false });
    onChange({ picked: a.picked.includes(label) ? a.picked.filter((l) => l !== label) : [...a.picked, label] });
  };
  const toggleOther = () => (q.multiple ? onChange({ otherOn: !a.otherOn }) : onChange({ otherOn: true, picked: [] }));

  return (
    <div className="question-options">
      {q.options.map((o) => (
        <label key={o.label} className={`question-option${a.picked.includes(o.label) ? " is-on" : ""}`}>
          <input type={type} name={name} checked={a.picked.includes(o.label)} onChange={() => toggle(o.label)} />
          <span className="question-option-text">
            <span className="question-option-label">
              {o.label}
              {o.recommended && <span className="question-rec">recomendada</span>}
            </span>
            {o.description && <span className="question-option-desc">{o.description}</span>}
          </span>
        </label>
      ))}
      {q.other && (
        <label className={`question-option is-other${a.otherOn ? " is-on" : ""}`}>
          <input type={type} name={name} checked={a.otherOn} onChange={toggleOther} />
          <span className="question-option-text">
            <span className="question-option-label">{q.other}</span>
            {a.otherOn && (
              <input
                className="question-input"
                placeholder="Escreva sua resposta"
                value={a.otherText}
                onChange={(e) => onChange({ otherText: e.target.value })}
                autoFocus
              />
            )}
          </span>
        </label>
      )}
    </div>
  );
}

function isComplete(q: QuestionEvent, a: Answer): boolean {
  if (q.mode === "confirm") return a.accept !== null;
  return a.picked.length > 0 || (a.otherOn && a.otherText.trim() !== "");
}

/** Texto que volta para o agente com as respostas. */
export function formatAnswers(questions: QuestionEvent[], answers: Answer[]): string {
  const lines = questions.map((q, i) => {
    const a = answers[i] ?? EMPTY;
    let reply: string;
    if (q.mode === "confirm") {
      reply = a.accept ? "Aceito" : "Não aceito";
      if (!a.accept && a.reason.trim()) reply += `. ${a.reason.trim()}`;
    } else {
      const parts = q.options.filter((o) => a.picked.includes(o.label)).map((o) => o.label);
      if (a.otherOn && a.otherText.trim()) parts.push(`${q.other ?? "Outro"}: ${a.otherText.trim()}`);
      reply = parts.join("; ");
    }
    return `${questions.length > 1 ? `${i + 1}. ` : ""}[${q.questionId}] ${q.question}\n   → ${reply}`;
  });
  return `Respostas às suas perguntas:\n${lines.join("\n")}`;
}
