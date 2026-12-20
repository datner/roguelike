/**
 * Runs a command and reports progress while it runs. `pi.exec` buffers until
 * the process exits, so a test run or bench showed its last "waiting for
 * another session" line for minutes after the heavy lock was taken (owner,
 * Dec 2026). This reports the elapsed time and the newest output line every
 * two seconds, which is what the TUI shows as the tool's live state.
 */

import { spawn } from "node:child_process";

export type StreamResult = { code: number | null; stdout: string; stderr: string };

export function streamExec(
  label: string,
  command: string,
  args: string[],
  opts: { cwd: string; signal?: AbortSignal; timeout: number },
  onProgress: (line: string) => void,
): Promise<StreamResult> {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd: opts.cwd, stdio: ["ignore", "pipe", "pipe"] });
    let stdout = "";
    let stderr = "";
    let newest = "";
    const began = Date.now();
    const remember = (chunk: string) => {
      const last = chunk.split(/[\r\n]+/).map((l) => l.trim()).filter(Boolean).pop();
      if (last) newest = last;
    };
    child.stdout.on("data", (raw: Buffer) => {
      const text = raw.toString("utf8");
      stdout += text;
      remember(text);
    });
    child.stderr.on("data", (raw: Buffer) => {
      const text = raw.toString("utf8");
      stderr += text;
      remember(text);
    });
    const say = () => {
      const secs = Math.round((Date.now() - began) / 1000);
      onProgress(`${label}: running ${secs}s${newest ? ` · ${newest.slice(0, 120)}` : ""}`);
    };
    say();
    const ticker = setInterval(say, 2_000);
    const stop = () => child.kill("SIGTERM");
    const timer = setTimeout(stop, opts.timeout);
    opts.signal?.addEventListener("abort", stop, { once: true });
    const done = () => {
      clearInterval(ticker);
      clearTimeout(timer);
      opts.signal?.removeEventListener("abort", stop);
    };
    child.on("error", (error) => {
      done();
      reject(error);
    });
    child.on("close", (code) => {
      done();
      resolve({ code, stdout, stderr });
    });
  });
}
