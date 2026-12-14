/**
 * text-file: the one door a project's text files go through.
 *
 * A project the kit is installed in may have no `.gitattributes`, and a
 * Windows checkout with `core.autocrlf` then hands every file over in CRLF,
 * sometimes with a byte order mark a Windows editor wrote. Code that reads a
 * file through `read` always sees LF and no mark, so a regex or a line split
 * behaves the same on every checkout. Code that rewrites a file asks
 * `readFormat` first and passes the answer to `write`, so the file keeps its
 * own line endings instead of coming back with two kinds mixed.
 *
 * The CHANGELOG reader once matched nothing on a CRLF checkout and let a
 * pending narrative pass the audit; each reader had its own answer to `\r`,
 * and the next one written without it would have repeated the bug. The test
 * beside this module fails on a text read anywhere else in `src/`.
 */

import fileSystem from "node:fs";

const BYTE_ORDER_MARK = "\uFEFF";
const LEADING_BYTE_ORDER_MARK = /^\uFEFF/;
const ANY_LINE_BREAK = /\r\n?/g;
const FIRST_LINE_BREAK = /\r\n|\n/;
const CRLF = "\r\n";
const LF = "\n";
const LF_FORMAT = Object.freeze({ eol: LF, hasBom: false });

function normalize(text) {
  const normalizedText = text
    .replace(LEADING_BYTE_ORDER_MARK, "")
    .replace(ANY_LINE_BREAK, LF);

  return normalizedText;
}

function read(filePath) {
  const rawText = fileSystem.readFileSync(filePath, "utf8");

  const text = normalize(rawText);
  return text;
}

/**
 * why: a file that does not exist yet is written the way the kit writes its
 * own files, LF and no mark. A file with both endings keeps the one its first
 * line uses, which is the one its editor wrote it with.
 */
function readFormat(filePath) {
  if (!fileSystem.existsSync(filePath)) {
    return LF_FORMAT;
  }

  const rawText = fileSystem.readFileSync(filePath, "utf8");

  const format = detectFormat(rawText);
  return format;
}

function detectFormat(rawText) {
  const firstLineBreak = rawText.match(FIRST_LINE_BREAK);
  const isCrlf = firstLineBreak !== null && firstLineBreak[0] === CRLF;

  const format = {
    eol: isCrlf ? CRLF : LF,
    hasBom: rawText.startsWith(BYTE_ORDER_MARK),
  };

  return format;
}

function format(text, textFormat = LF_FORMAT) {
  const lfText = normalize(text);
  const body = textFormat.eol === CRLF ? lfText.replaceAll(LF, CRLF) : lfText;

  const formattedText = textFormat.hasBom ? `${BYTE_ORDER_MARK}${body}` : body;
  return formattedText;
}

function write(filePath, text, textFormat = LF_FORMAT) {
  fileSystem.writeFileSync(filePath, format(text, textFormat));
}

export const TextFile = {
  normalize,
  read,
  readFormat,
  detectFormat,
  format,
  write,
};
