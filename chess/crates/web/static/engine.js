"use strict";

// Runs the engine inside the page. Rules requests run on the main thread; move
// choice and analysis each get a worker, so neither blocks the board.
(() => {
  const host = (bytes) => {
    let wasm;
    const ready = WebAssembly.instantiate(bytes, { env: { now_ms: () => performance.now() } })
      .then(({ instance }) => { wasm = instance.exports; });
    const write = (text) => {
      const data = new TextEncoder().encode(text);
      const ptr = wasm.alloc(data.length);
      new Uint8Array(wasm.memory.buffer, ptr, data.length).set(data);
      return [ptr, data.length];
    };
    return async (path, body) => {
      await ready;
      const ptr = wasm.call(...write(path), ...write(body));
      const reply = new Uint8Array(wasm.memory.buffer, ptr, wasm.reply_len());
      const text = new TextDecoder().decode(reply.subarray(1));
      if (reply[0] !== 0) throw new Error(text);
      return JSON.parse(text);
    };
  };

  const bytes = Uint8Array.from(atob(window.ENGINE_WASM), (c) => c.charCodeAt(0));
  const local = host(bytes);

  const workerSource = `const host = ${host};
    let engine;
    onmessage = async ({ data }) => {
      if (data.bytes) { engine = host(data.bytes); return; }
      try { postMessage({ value: await engine(data.path, data.body) }); }
      catch (error) { postMessage({ error: error.message }); }
    };`;
  const workerUrl = URL.createObjectURL(new Blob([workerSource], { type: "text/javascript" }));

  // One request at a time. A newer request replaces one still running; the old
  // promise is left unsettled because the app no longer wants its answer.
  const channel = () => {
    let worker = null;
    let waiting = null;
    return (path, body) => {
      if (waiting) { worker.terminate(); worker = null; }
      if (!worker) {
        worker = new Worker(workerUrl);
        worker.postMessage({ bytes });
      }
      return new Promise((resolve, reject) => {
        waiting = { resolve, reject };
        const settle = (action, value) => { waiting = null; action(value); };
        worker.onmessage = ({ data }) => data.error === undefined
          ? settle(resolve, data.value)
          : settle(reject, new Error(data.error));
        worker.onerror = (event) => {
          worker.terminate();
          worker = null;
          settle(reject, new Error(event.message || "the engine stopped"));
        };
        worker.postMessage({ path, body });
      });
    };
  };

  const channels = { "/api/move": channel(), "/api/analyse": channel() };
  window.engineApi = (path, body) => (channels[path] ?? local)(path, body);
})();
