import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { useAuth } from "../hooks/useAuth";
import { invoke } from "@tauri-apps/api/core";
import { indexMemory, memoryConfigured } from "../lib/api";
import { createMeeting, endMeeting, listMeetings } from "../lib/meetings";
import type { Meeting } from "../types/meeting";

function formatDate(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleString();
}

function formatDuration(start: string, end: string | null): string {
  if (!end) return "—";
  const ms = new Date(end).getTime() - new Date(start).getTime();
  const sec = Math.max(0, Math.round(ms / 1000));
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${m}m ${s}s`;
}

export default function MeetingNotes() {
  const { user, configured } = useAuth();
  const [meetings, setMeetings] = useState<Meeting[]>([]);
  const [activeMeeting, setActiveMeeting] = useState<Meeting | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function refresh() {
    try {
      setMeetings(await listMeetings());
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    if (configured) refresh();
  }, [configured]);

  async function startRecording() {
    if (!user) return;
    setError(null);
    setBusy(true);
    let createdId: string | null = null;
    try {
      const m = await createMeeting(
        user.id,
        `Meeting ${new Date().toLocaleString()}`,
      );
      createdId = m.id;
      // Start the cpal stream BEFORE flipping UI to "active" so a mic
      // failure doesn't leave us stuck in recording state.
      await invoke("recording_start", { meetingId: m.id });
      setActiveMeeting(m);
      await refresh();
    } catch (e) {
      setError(String(e));
      // Clean up the orphan meeting row if recording_start failed.
      if (createdId) {
        try {
          await endMeeting(createdId, {});
        } catch {
          // best effort
        }
      }
    } finally {
      setBusy(false);
    }
  }

  async function stopRecording() {
    if (!activeMeeting || !user) return;
    setError(null);
    setBusy(true);
    try {
      // recording_stop returns the Whisper transcript text.
      const transcript = await invoke<string>("recording_stop");
      await endMeeting(activeMeeting.id, { transcript });

      // Index the transcript in the vector memory so chat can RAG over it.
      // Best-effort — failing to index shouldn't break the meeting save.
      if (transcript.trim().length > 0) {
        try {
          if (await memoryConfigured()) {
            await indexMemory(user.id, {
              content: transcript,
              source: "audio",
              metadata: { meeting_id: activeMeeting.id },
            });
          }
        } catch (e) {
          console.warn("memory indexing failed:", e);
        }
      }

      setActiveMeeting(null);
      await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  if (!configured) {
    return (
      <div>
        <h1 className="text-2xl font-semibold text-gray-900">Meeting Notes</h1>
        <p className="mt-2 text-sm text-amber-600">
          Configure Supabase in <code>.env</code> to use meeting notes.
        </p>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-baseline justify-between border-b border-gray-200 pb-3">
        <h1 className="text-2xl font-semibold text-gray-900">Meeting Notes</h1>
        {activeMeeting ? (
          <button
            onClick={stopRecording}
            disabled={busy}
            className="rounded-md bg-red-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-700 disabled:opacity-50"
          >
            ■ Stop recording
          </button>
        ) : (
          <button
            onClick={startRecording}
            disabled={busy}
            className="rounded-md bg-blue-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-blue-700 disabled:opacity-50"
          >
            ● Start recording
          </button>
        )}
      </div>

      {error && (
        <div className="mt-4 rounded-md border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      <div className="flex-1 overflow-y-auto py-4">
        {meetings.length === 0 ? (
          <div className="text-center text-sm text-gray-400">
            No meetings yet. Click <em>Start recording</em> to capture one.
          </div>
        ) : (
          <ul className="divide-y divide-gray-200">
            {meetings.map((m) => (
              <li key={m.id}>
                <Link
                  to={`/meetings/${m.id}`}
                  className="flex items-center justify-between gap-4 py-3 hover:bg-gray-50"
                >
                  <div className="min-w-0">
                    <div className="truncate text-sm font-medium text-gray-900">
                      {m.title ?? formatDate(m.started_at)}
                    </div>
                    <div className="truncate text-xs text-gray-500">
                      {formatDate(m.started_at)} · duration{" "}
                      {formatDuration(m.started_at, m.ended_at)}
                    </div>
                  </div>
                  <div className="text-xs text-gray-400">
                    {m.summary ? "summarized" : m.transcript ? "transcribed" : "—"}
                  </div>
                </Link>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
