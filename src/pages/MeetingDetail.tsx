import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { chatComplete } from "../lib/api";
import { endMeeting, getMeeting } from "../lib/meetings";
import type { Meeting } from "../types/meeting";

export default function MeetingDetail() {
  const { id } = useParams<{ id: string }>();
  const [meeting, setMeeting] = useState<Meeting | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [summarizing, setSummarizing] = useState(false);

  useEffect(() => {
    if (!id) return;
    let cancelled = false;
    getMeeting(id)
      .then((m) => {
        if (cancelled) return;
        setMeeting(m);
        setLoading(false);
      })
      .catch((e) => {
        if (cancelled) return;
        setError(String(e));
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [id]);

  async function summarize() {
    if (!meeting?.transcript) return;
    setSummarizing(true);
    setError(null);
    try {
      const reply = await chatComplete({
        messages: [
          {
            role: "user",
            content: `Summarize the following meeting transcript. Focus on decisions, action items, and unresolved questions. Use bullets.\n\n${meeting.transcript}`,
          },
        ],
        systemPrompt:
          "You are a careful meeting note-taker. Be concise and use bullet points.",
      });
      const updated = await endMeeting(meeting.id, {
        transcript: meeting.transcript,
        summary: reply.content,
      });
      setMeeting(updated);
    } catch (e) {
      setError(String(e));
    } finally {
      setSummarizing(false);
    }
  }

  if (loading) {
    return <div className="text-sm text-gray-500">Loading meeting…</div>;
  }
  if (!meeting) {
    return (
      <div>
        <Link to="/meetings" className="text-sm text-blue-600 hover:underline">
          ← All meetings
        </Link>
        <div className="mt-4 text-sm text-gray-500">Meeting not found.</div>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="border-b border-gray-200 pb-3">
        <Link to="/meetings" className="text-xs text-blue-600 hover:underline">
          ← All meetings
        </Link>
        <div className="mt-1 flex items-baseline justify-between gap-4">
          <h1 className="truncate text-2xl font-semibold text-gray-900">
            {meeting.title ?? "Untitled"}
          </h1>
          <div className="text-xs text-gray-500">
            {new Date(meeting.started_at).toLocaleString()}
          </div>
        </div>
      </div>

      {error && (
        <div className="mt-4 rounded-md border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      <div className="flex-1 space-y-6 overflow-y-auto py-4">
        <section>
          <div className="mb-2 flex items-center justify-between">
            <h2 className="text-sm font-semibold text-gray-900">Summary</h2>
            <button
              onClick={summarize}
              disabled={!meeting.transcript || summarizing}
              className="rounded-md bg-blue-600 px-3 py-1 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
            >
              {summarizing
                ? "Summarizing…"
                : meeting.summary
                  ? "Re-summarize"
                  : "Summarize"}
            </button>
          </div>
          {meeting.summary ? (
            <pre className="whitespace-pre-wrap rounded-md border border-gray-200 bg-gray-50 p-3 text-sm text-gray-800">
              {meeting.summary}
            </pre>
          ) : (
            <p className="text-xs text-gray-400">
              {meeting.transcript
                ? "Click Summarize to generate AI notes."
                : "No transcript yet — recording will populate this in Phase 5."}
            </p>
          )}
        </section>

        <section>
          <h2 className="mb-2 text-sm font-semibold text-gray-900">Transcript</h2>
          {meeting.transcript ? (
            <pre className="whitespace-pre-wrap rounded-md border border-gray-200 bg-white p-3 text-xs leading-relaxed text-gray-800">
              {meeting.transcript}
            </pre>
          ) : (
            <p className="text-xs text-gray-400">
              No transcript yet. Phase 5 wires up audio capture + transcription.
            </p>
          )}
        </section>
      </div>
    </div>
  );
}
