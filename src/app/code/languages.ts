import { css } from "@codemirror/lang-css";
import { html } from "@codemirror/lang-html";
import { javascript } from "@codemirror/lang-javascript";
import { json } from "@codemirror/lang-json";
import { rust } from "@codemirror/lang-rust";
import { HighlightStyle, indentUnit, syntaxHighlighting } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import { tags as t } from "@lezer/highlight";

/** Só para marcação, estilo e JSON: no Rust, campos e propriedades continuam sem cor. */
const markupColors = syntaxHighlighting(
  HighlightStyle.define([
    { tag: t.tagName, color: "#e08a63" },
    { tag: t.propertyName, color: "#8fb8c9" },
    { tag: [t.className, t.labelName], color: "#e3c58b" },
    { tag: [t.unit, t.color], color: "#d8a648" },
  ]),
);

/**
 * Gramáticas embutidas; o manifesto de uma extensão do editor escolhe uma pelo nome
 * (a mesma lista está em `src-tauri/src/app/editor_extensions.rs`). `markdown` não está aqui:
 * o arquivo abre no editor formatado.
 */
const GRAMMARS: Record<string, (path: string) => Extension> = {
  rust: () => [rust(), indentUnit.of("    ")],
  typescript: (path) => javascript({ typescript: true, jsx: path.toLowerCase().endsWith("x") }),
  json: () => [json(), markupColors],
  html: () => [html({ autoCloseTags: false }), markupColors],
  css: () => [css(), markupColors],
};

/** Sem gramática, o arquivo aparece como texto puro. */
export const grammarFor = (language: string | null, path: string): Extension =>
  (language && GRAMMARS[language]?.(path)) || [];
