"use strict";

// The text variation selector stops the pawn being drawn as an emoji.
const GLYPHS = { k: "\u265A", q: "\u265B", r: "\u265C", b: "\u265D", n: "\u265E", p: "\u265F\uFE0E" };
const NAMES = { k: "king", q: "queen", r: "rook", b: "bishop", n: "knight", p: "pawn" };
const FILES = "abcdefgh";
const $ = (id) => document.getElementById(id);

// The game is fully described by the start position and the moves.
const game = { fen: null, moves: [], side: "w", level: 3, seed: 0 };
let state = null;      // the server's view of the current position
let selected = null;
let flipped = false;
let thinking = false;
let pending = false;   // the board shown is older than the game
let version = 0;       // bumped whenever the game changes, to drop late replies

async function api(path, extra = {}) {
  const body = { fen: game.fen, moves: game.moves, level: game.level, seed: game.seed, ...extra };
  // The single-file build runs the engine in the page instead of on a server.
  if (window.engineApi) return window.engineApi(path, JSON.stringify(body));
  const response = await fetch(path, { method: "POST", body: JSON.stringify(body) });
  const data = await response.json();
  if (!response.ok) throw new Error(data.error);
  return data;
}

function pieces(fen) {
  const map = {};
  fen.split(" ")[0].split("/").forEach((row, i) => {
    let file = 0;
    for (const c of row) {
      if (/\d/.test(c)) file += Number(c);
      else map[FILES[file++] + (8 - i)] = c;
    }
  });
  return map;
}

function pieceElement(c) {
  const span = document.createElement("span");
  span.className = "piece " + (c === c.toUpperCase() ? "white" : "black");
  span.textContent = GLYPHS[c.toLowerCase()];
  return span;
}

const humanToMove = () => state && !pending && !state.outcome && !thinking && (game.side === "both" || game.side === state.turn);

function render() {
  const board = $("board");
  board.replaceChildren();
  if (!state) return;
  const map = pieces(state.fen);
  const last = game.moves.at(-1);
  const targets = selected ? state.legal.filter((m) => m.startsWith(selected)).map((m) => m.slice(2, 4)) : [];
  for (let row = 0; row < 8; row++) {
    for (let col = 0; col < 8; col++) {
      const file = flipped ? 7 - col : col;
      const rank = flipped ? row + 1 : 8 - row;
      const name = FILES[file] + rank;
      const sq = document.createElement("button");
      sq.className = "sq " + ((file + rank) % 2 ? "dark" : "light");
      sq.dataset.square = name;
      const piece = map[name];
      sq.setAttribute("aria-label", piece
        ? `${name} ${piece === piece.toUpperCase() ? "white" : "black"} ${NAMES[piece.toLowerCase()]}`
        : name);
      if (last && (last.slice(0, 2) === name || last.slice(2, 4) === name)) sq.classList.add("last");
      if (selected === name) sq.classList.add("selected");
      if (state.check === name) sq.classList.add("check");
      if (targets.includes(name)) sq.classList.add("target");
      if (piece) {
        sq.classList.add("occupied");
        const el = pieceElement(piece);
        el.draggable = true;
        el.addEventListener("dragstart", (e) => {
          e.dataTransfer.setData("text/plain", name);
          // Re-rendering during dragstart would cancel the drag.
          setTimeout(() => { if (humanToMove()) { selected = name; render(); } });
        });
        sq.append(el);
      }
      for (const [show, kind, text] of [[col === 0, "rank", rank], [row === 7, "file", FILES[file]]]) {
        if (!show) continue;
        const label = document.createElement("span");
        label.className = "coord " + kind;
        label.textContent = text;
        sq.append(label);
      }
      sq.addEventListener("click", () => click(name));
      sq.addEventListener("dragover", (e) => e.preventDefault());
      sq.addEventListener("drop", (e) => {
        e.preventDefault();
        tryMove(e.dataTransfer.getData("text/plain"), name);
      });
      board.append(sq);
    }
  }
  $("evalbar").classList.toggle("flipped", flipped);
  $("undo").disabled = !canUndo();
  renderMoves();
  $("status").textContent = state.outcome
    ? `${state.outcome.reason} (${state.outcome.result})`
    : thinking ? "Engine is thinking…"
    : `${state.turn === "w" ? "White" : "Black"} to move${state.check ? " (check)" : ""}`;
}

function renderMoves() {
  const list = $("moves");
  list.replaceChildren();
  const cell = (text) => {
    const li = document.createElement("li");
    li.textContent = text;
    list.append(li);
  };
  const offset = state.startTurn === "b" ? 1 : 0;
  for (let i = 0; i < state.san.length + offset; i++) {
    if (i % 2 === 0) cell(`${state.startNumber + i / 2}.`);
    cell(i < offset ? "…" : state.san[i - offset]);
  }
  list.scrollTop = list.scrollHeight;
}

function click(square) {
  if (!humanToMove()) return;
  if (selected && state.legal.some((m) => m.startsWith(selected + square))) {
    tryMove(selected, square);
  } else {
    selected = state.legal.some((m) => m.startsWith(square)) && selected !== square ? square : null;
    render();
  }
}

async function tryMove(from, to) {
  if (!humanToMove()) return;
  const matches = state.legal.filter((m) => m.startsWith(from + to));
  if (matches.length === 0) {
    selected = null;
    render();
    return;
  }
  let move = matches[0];
  if (matches.length > 1) {
    const atVersion = version;
    const choice = await choosePromotion(state.turn);
    if (atVersion !== version) return;
    if (!choice) {
      selected = null;
      render();
      return;
    }
    move = from + to + choice;
  }
  game.moves.push(move);
  await update();
}

function choosePromotion(turn) {
  const dialog = $("promotion");
  return new Promise((resolve) => {
    const choices = $("promotion-choices");
    choices.replaceChildren();
    for (const c of "qrbn") {
      const button = document.createElement("button");
      button.dataset.piece = c;
      button.setAttribute("aria-label", NAMES[c]);
      button.append(pieceElement(turn === "w" ? c.toUpperCase() : c));
      button.addEventListener("click", () => dialog.close(c));
      choices.append(button);
    }
    dialog.returnValue = "";
    dialog.addEventListener("close", () => resolve(dialog.returnValue), { once: true });
    dialog.showModal();
  });
}

// Refresh after any change to the game, then let the engine reply if it is due.
async function update() {
  const current = ++version;
  selected = null;
  thinking = false;
  pending = true;
  $("pgnbox").hidden = true;
  try {
    const next = await api("/api/position");
    if (current !== version) return;
    state = next;
    pending = false;
    render();
    analyse(current);
    if (!state.outcome && game.side !== "both" && state.turn !== game.side) {
      thinking = true;
      render();
      const reply = await api("/api/move");
      if (current !== version) return;
      game.moves.push(reply.move);
      await update();
    }
  } catch (error) {
    thinking = false;
    render();
    $("status").textContent = `Error: ${error.message}`;
  }
}

async function analyse(current) {
  const clear = () => {
    $("eval").textContent = "";
    $("line").textContent = "";
    $("evalfill").style.height = "50%";
  };
  clear();
  if (!$("analysis").checked) return;
  if (state.outcome) {
    const r = state.outcome.result;
    $("evalfill").style.height = r === "1-0" ? "100%" : r === "0-1" ? "0%" : "50%";
    return;
  }
  $("eval").textContent = "Analysing…";
  try {
    const info = await api("/api/analyse");
    if (current !== version || !$("analysis").checked || !info) return;
    let text;
    let share;
    if (info.mate !== null) {
      text = `${info.mate > 0 ? "White" : "Black"} mates in ${Math.abs(info.mate)}`;
      share = info.mate > 0 ? 100 : 0;
    } else {
      const pawns = info.score / 100;
      text = `${pawns > 0 ? "+" : ""}${pawns.toFixed(2)}`;
      share = 100 / (1 + Math.exp(-pawns / 2));
    }
    $("eval").textContent = `Evaluation ${text} (depth ${info.depth})`;
    $("line").textContent = `Best line: ${info.line.join(" ")}`;
    $("evalfill").style.height = `${share}%`;
  } catch (error) {
    $("eval").textContent = `Analysis failed: ${error.message}`;
  }
}

async function newGame() {
  const fen = $("fen").value.trim() || null;
  if (fen) {
    try {
      await api("/api/position", { fen, moves: [] });
    } catch (error) {
      $("status").textContent = `Error: ${error.message}`;
      return;
    }
  }
  game.fen = fen;
  game.moves = [];
  game.side = $("side").value;
  game.level = Number($("level").value);
  game.seed = Math.floor(Math.random() * 2 ** 48);
  flipped = game.side === "b";
  await update();
}

// Against the engine, undo returns to your previous turn.
function undoLength() {
  if (game.side === "both") return game.moves.length - 1;
  const startTurn = state.startTurn;
  for (let n = game.moves.length - 1; n >= 0; n--) {
    const turn = n % 2 === 0 ? startTurn : startTurn === "w" ? "b" : "w";
    if (turn === game.side) return n;
  }
  return -1;
}

const canUndo = () => state !== null && undoLength() >= 0 && game.moves.length > 0;

async function undo() {
  if (!canUndo()) return;
  game.moves.length = undoLength();
  await update();
}

async function exportPgn() {
  const name = (colour) => game.side === "both" || game.side === colour
    ? "Human"
    : `Brasswing level ${game.level}`;
  const date = new Date();
  const two = (n) => String(n).padStart(2, "0");
  const { pgn } = await api("/api/pgn", {
    white: name("w"),
    black: name("b"),
    date: `${date.getFullYear()}.${two(date.getMonth() + 1)}.${two(date.getDate())}`,
  });
  $("pgn").value = pgn;
  $("download").href = "data:application/x-chess-pgn;charset=utf-8," + encodeURIComponent(pgn);
  // Embedded pages may not start downloads; copying works there.
  $("download").hidden = window.self !== window.top;
  $("pgnbox").hidden = false;
}

async function init() {
  const levels = await api("/api/levels", { fen: null, moves: [] });
  levels.forEach((label, i) => $("level").add(new Option(label, i + 1)));
  $("level").value = game.level;
  $("new").addEventListener("click", newGame);
  $("undo").addEventListener("click", undo);
  $("flip").addEventListener("click", () => { flipped = !flipped; render(); });
  $("export").addEventListener("click", exportPgn);
  $("copy").addEventListener("click", async () => {
    $("pgn").select();
    try {
      await navigator.clipboard.writeText($("pgn").value);
      $("copy").textContent = "Copied";
    } catch {
      $("copy").textContent = "Selected: press Ctrl/Cmd+C";
    }
    setTimeout(() => { $("copy").textContent = "Copy PGN"; }, 2000);
  });
  $("analysis").addEventListener("change", () => analyse(version));
  // The level may be changed during a game.
  $("level").addEventListener("change", () => { game.level = Number($("level").value); });
  // Keep the game across a reload of the hosted page.
  const hot = window.claude?.hot;
  hot?.snapshot(() => ({ ...game, flipped }));
  const start = async (saved) => {
    if (!saved?.moves) return newGame();
    ({ flipped } = saved);
    for (const key of Object.keys(game)) game[key] = saved[key];
    $("side").value = game.side;
    $("level").value = game.level;
    $("fen").value = game.fen ?? "";
    await update();
  };
  if (hot?.ready) hot.ready(start);
  else await start(hot?.data);
}

init();
