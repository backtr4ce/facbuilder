import { element } from "./controls";
import type { Project } from "./editor";

async function call<T>(name: string, args: object): Promise<T> {
  const response = await fetch("/mcp", {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Accept: "application/json, text/event-stream",
      "Mcp-Protocol-Version": "2025-06-18",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name, arguments: args },
    }),
  });
  if (!response.ok)
    throw new Error(`Foundry session request failed (${response.status}).`);
  const { result, error } = await response.json();
  if (error || result?.isError || !result?.structuredContent)
    throw new Error(
      error?.message ??
        result?.content?.[0]?.text ??
        "Missing session response",
    );
  return result.structuredContent;
}

export function sessionControls(
  current: () => Project,
  open: (project: Project) => Promise<void>,
) {
  const id = element<HTMLInputElement>("session-id");
  const message = element("session-message");
  const start = element<HTMLButtonElement>("session-start");
  const load = element<HTMLButtonElement>("session-load");
  async function request(action: () => Promise<void>) {
    start.disabled = load.disabled = id.disabled = true;
    message.textContent = "Working…";
    try {
      await action();
    } catch (error) {
      message.textContent =
        error instanceof Error ? error.message : String(error);
    } finally {
      start.disabled = load.disabled = id.disabled = false;
    }
  }
  start.onclick = () =>
    request(async () => {
      const session = await call<{ session_id: string }>("open_session", {
        project: current(),
      });
      id.value = session.session_id;
      id.disabled = false;
      id.select();
      message.textContent =
        "Share the selected ID with your agent. Load the session to see its edits.";
    });
  load.onclick = () =>
    request(async () => {
      const session_id = id.value.trim();
      if (!session_id) throw new Error("Enter a session ID first.");
      const { data, revision } = await call<{
        data: Project;
        revision: number;
      }>("read_session", { session_id, view: "project" });
      if (
        !confirm(
          `Open revision ${revision}? This replaces the current editor project. Unsaved local changes will be lost.`,
        )
      ) {
        message.textContent = "Kept your current project.";
        return;
      }
      await open(data);
      message.textContent = `Loaded revision ${revision}.`;
      element<HTMLDialogElement>("design-code-dialog").close();
    });
}
