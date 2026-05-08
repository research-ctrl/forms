import { useEffect, useState } from "react";
import ChatInput from "../components/ChatInput";
import ChatMessage from "../components/ChatMessage";
import { useAuth } from "../hooks/useAuth";
import { useAutoScroll } from "../hooks/useAutoScroll";
import {
  chatComplete,
  llmConfiguredProviders,
  memoryConfigured,
  searchMemory,
} from "../lib/api";
import { countMemories, type MemoryCounts } from "../lib/memory";
import type { Message } from "../types/chat";
import type { MemoryHit } from "../types/memory";

const BASE_SYSTEM_PROMPT = `You are Littlebird, a desktop AI assistant.

You do NOT have real-time access to the user's screen, mic, files, browser, or applications. You can only see:
  1. The user's current message.
  2. Snippets from a captured-memory store, if any are explicitly included below under "Captured memory".

Behavior rules:
  - If the user asks about their screen, what they're working on, or "what's going on on my pc" and no Captured memory snippets are provided, say so directly: explain that you only see snippets from past captures and that they need to enable screen capture (Settings → Screen capture → Start) or record a meeting to give you context. Do not pretend.
  - If Captured memory snippets ARE provided, ground your answer in them and cite them as [1], [2], etc.
  - Be concise. Markdown is fine.`;

function buildSystemPrompt(hits: MemoryHit[]): string {
  if (hits.length === 0) {
    return `${BASE_SYSTEM_PROMPT}\n\n(No captured memory snippets matched this query.)`;
  }
  const ctx = hits
    .map(
      (h, i) =>
        `[${i + 1}] source=${h.source} similarity=${h.similarity.toFixed(2)}\n${h.content}`,
    )
    .join("\n\n");
  return `${BASE_SYSTEM_PROMPT}\n\nCaptured memory:\n${ctx}`;
}

export default function Chat() {
  const auth = useAuth();
  const [messages, setMessages] = useState<Message[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [providers, setProviders] = useState<string[] | null>(null);
  const [memoryReady, setMemoryReady] = useState<boolean>(false);
  const [memCounts, setMemCounts] = useState<MemoryCounts | null>(null);
  const [lastProvider, setLastProvider] = useState<{
    provider: string;
    model: string;
  } | null>(null);
  const [lastHits, setLastHits] = useState<MemoryHit[]>([]);
  const scrollRef = useAutoScroll([messages.length, loading]);

  useEffect(() => {
    llmConfiguredProviders()
      .then(setProviders)
      .catch(() => setProviders([]));
    memoryConfigured()
      .then(setMemoryReady)
      .catch(() => setMemoryReady(false));
    countMemories()
      .then(setMemCounts)
      .catch(() => setMemCounts(null));
  }, []);

  // Refresh memory count after each turn, so the user sees new captures land.
  useEffect(() => {
    if (!memoryReady) return;
    countMemories()
      .then(setMemCounts)
      .catch(() => {
        // ignore
      });
  }, [messages.length, memoryReady]);

  async function send(text: string) {
    setError(null);
    const next: Message[] = [...messages, { role: "user", content: text }];
    setMessages(next);
    setLoading(true);

    let hits: MemoryHit[] = [];
    if (memoryReady && auth.user) {
      try {
        hits = await searchMemory({
          userId: auth.user.id,
          query: text,
          threshold: 0.5,
          limit: 5,
        });
      } catch {
        // memory failure shouldn't block chat
        hits = [];
      }
    }
    setLastHits(hits);

    try {
      const reply = await chatComplete({
        messages: next,
        systemPrompt: buildSystemPrompt(hits),
      });
      setMessages([...next, { role: "assistant", content: reply.content }]);
      setLastProvider({ provider: reply.provider, model: reply.model });
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  const noProviders = providers !== null && providers.length === 0;

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-baseline justify-between border-b border-gray-200 pb-3">
        <h1 className="text-2xl font-semibold text-gray-900">Chat</h1>
        <div className="text-xs text-gray-500">
          {providers === null ? (
            "checking providers…"
          ) : providers.length === 0 ? (
            <span className="text-amber-600">
              No LLM provider keys set. Add one to <code>.env</code>.
            </span>
          ) : (
            <>
              fallback:{" "}
              <span className="font-mono">{providers.join(" → ")}</span>
              {memoryReady && memCounts && (
                <span className="ml-3 text-emerald-600">
                  memory: {memCounts.total} ({memCounts.screen} screen,{" "}
                  {memCounts.audio} audio)
                </span>
              )}
            </>
          )}
        </div>
      </div>

      <div ref={scrollRef} className="flex-1 space-y-4 overflow-y-auto py-6">
        {messages.length === 0 && (
          <div className="space-y-3 text-center text-sm text-gray-400">
            {!memoryReady ? (
              <p>
                Configure Supabase + Gemini in <code>.env</code> to enable
                memory search.
              </p>
            ) : memCounts && memCounts.total === 0 ? (
              <div className="mx-auto max-w-md rounded-lg border border-amber-200 bg-amber-50 p-4 text-left text-amber-800">
                <p className="font-semibold">Memory is empty.</p>
                <p className="mt-1 text-xs">
                  The chat doesn't see your screen or mic in real time — it
                  only sees text you've captured into Supabase. To give it
                  context:
                </p>
                <ul className="mt-2 list-disc pl-5 text-xs">
                  <li>
                    <strong>Settings → Screen capture → Start</strong> for
                    rolling OCR of your screen.
                  </li>
                  <li>
                    <strong>Meeting Notes → Start recording</strong> for an
                    audio meeting transcript.
                  </li>
                </ul>
              </div>
            ) : (
              <p>
                Start a conversation. Relevant captured memory will be
                retrieved automatically.
              </p>
            )}
          </div>
        )}
        {messages.map((m, i) => (
          <ChatMessage key={i} message={m} />
        ))}
        {loading && (
          <div className="flex justify-start">
            <div className="rounded-2xl bg-gray-100 px-4 py-2 text-sm text-gray-500">
              <span className="inline-block animate-pulse">thinking…</span>
            </div>
          </div>
        )}
        {error && (
          <div className="rounded-md border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
            <div className="font-semibold">Error</div>
            <div className="mt-1 whitespace-pre-wrap font-mono">{error}</div>
          </div>
        )}
      </div>

      <div className="border-t border-gray-200 pt-3">
        <ChatInput disabled={loading || noProviders} onSubmit={send} />
        <div className="mt-2 flex items-center justify-between text-xs text-gray-400">
          <div>
            {lastHits.length > 0 && (
              <span>
                used {lastHits.length} memory{" "}
                {lastHits.length === 1 ? "snippet" : "snippets"}
              </span>
            )}
          </div>
          {lastProvider && (
            <div>
              answered by{" "}
              <span className="font-mono">
                {lastProvider.provider}/{lastProvider.model}
              </span>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
