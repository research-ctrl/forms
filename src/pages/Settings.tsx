import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useAuth } from "../hooks/useAuth";
import { audioProbe, type AudioDeviceInfo } from "../lib/api";
import { supabase } from "../lib/supabase";

interface AppStatus {
  llm_providers: string[];
  memory_configured: boolean;
  capture_running: boolean;
  capture_paused: boolean;
  recording: boolean;
}

const CAPTURE_INTERVAL_DEFAULT = 30;

export default function Settings() {
  const { user, configured } = useAuth();
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [audioInfo, setAudioInfo] = useState<AudioDeviceInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [interval, setInterval] = useState<number>(CAPTURE_INTERVAL_DEFAULT);

  async function refresh() {
    try {
      setStatus(await invoke<AppStatus>("app_status"));
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    refresh();
    audioProbe()
      .then(setAudioInfo)
      .catch((e) => setError(`audio probe: ${String(e)}`));
  }, []);

  async function startCapture() {
    if (!user) return;
    setError(null);
    try {
      await invoke("capture_start", {
        userId: user.id,
        intervalSecs: interval,
      });
      refresh();
    } catch (e) {
      setError(String(e));
    }
  }

  async function stopCapture() {
    setError(null);
    try {
      await invoke("capture_stop");
      refresh();
    } catch (e) {
      setError(String(e));
    }
  }

  async function togglePause() {
    if (!status) return;
    setError(null);
    try {
      await invoke("capture_set_paused", { paused: !status.capture_paused });
      refresh();
    } catch (e) {
      setError(String(e));
    }
  }

  async function signOut() {
    await supabase.auth.signOut();
  }

  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <h1 className="border-b border-gray-200 pb-3 text-2xl font-semibold text-gray-900">
        Settings
      </h1>

      {error && (
        <div className="mt-4 rounded-md border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
          {error}
        </div>
      )}

      <div className="space-y-6 py-6">
        {/* Account */}
        <Section title="Account">
          {!configured ? (
            <Row label="Supabase">
              <span className="text-amber-600">
                not configured (set <code>VITE_SUPABASE_URL</code> and{" "}
                <code>VITE_SUPABASE_ANON_KEY</code> in <code>.env</code>)
              </span>
            </Row>
          ) : user ? (
            <>
              <Row label="Email">{user.email ?? "—"}</Row>
              <Row label="User ID">
                <code className="font-mono text-xs">{user.id}</code>
              </Row>
              <Row label="">
                <button
                  onClick={signOut}
                  className="rounded-md border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-50"
                >
                  Sign out
                </button>
              </Row>
            </>
          ) : (
            <Row label="Status">not signed in</Row>
          )}
        </Section>

        {/* LLM */}
        <Section title="LLM router">
          <Row label="Fallback chain">
            {status === null ? (
              "…"
            ) : status.llm_providers.length === 0 ? (
              <span className="text-amber-600">no provider keys set</span>
            ) : (
              <span className="font-mono text-xs">
                {status.llm_providers.join(" → ")}
              </span>
            )}
          </Row>
        </Section>

        {/* Memory */}
        <Section title="Memory">
          <Row label="Embedding + pgvector">
            {status === null
              ? "…"
              : status.memory_configured
                ? "configured"
                : "not configured (need GEMINI_API_KEY + Supabase)"}
          </Row>
        </Section>

        {/* Screen capture */}
        <Section title="Screen capture">
          <Row label="Status">
            {status === null
              ? "…"
              : status.capture_running
                ? status.capture_paused
                  ? "running (paused)"
                  : "running"
                : "stopped"}
          </Row>
          <Row label="Interval (sec)">
            <input
              type="number"
              min={5}
              max={600}
              value={interval}
              onChange={(e) => setInterval(Number(e.target.value))}
              disabled={status?.capture_running}
              className="w-24 rounded-md border border-gray-300 px-2 py-1 text-xs focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500 disabled:opacity-50"
            />
          </Row>
          <Row label="">
            <div className="flex gap-2">
              {status?.capture_running ? (
                <>
                  <button
                    onClick={togglePause}
                    className="rounded-md border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-50"
                  >
                    {status.capture_paused ? "Resume" : "Pause"}
                  </button>
                  <button
                    onClick={stopCapture}
                    className="rounded-md bg-red-600 px-3 py-1 text-xs font-medium text-white hover:bg-red-700"
                  >
                    Stop
                  </button>
                </>
              ) : (
                <button
                  onClick={startCapture}
                  disabled={!user || !status?.memory_configured}
                  className="rounded-md bg-blue-600 px-3 py-1 text-xs font-medium text-white hover:bg-blue-700 disabled:opacity-50"
                >
                  Start
                </button>
              )}
            </div>
          </Row>
          <Row label="">
            <span className="text-xs text-gray-500">
              OCR currently stubbed; the loop runs but won't index real text
              until <code>capture/screen_*.rs</code> is implemented.
            </span>
          </Row>
        </Section>

        {/* Audio */}
        <Section title="Audio recording">
          <Row label="Status">
            {status === null ? "…" : status.recording ? "recording" : "idle"}
          </Row>
          <Row label="Host">
            {audioInfo === null ? "probing…" : audioInfo.host}
          </Row>
          <Row label="Default mic">
            {audioInfo === null ? (
              "…"
            ) : audioInfo.error ? (
              <span className="text-amber-600">error: {audioInfo.error}</span>
            ) : (
              audioInfo.device_name ?? "(unnamed)"
            )}
          </Row>
          {audioInfo?.sample_rate && (
            <Row label="Format">
              <span className="font-mono text-xs">
                {audioInfo.sample_rate} Hz, {audioInfo.channels}ch,{" "}
                {audioInfo.sample_format}
              </span>
            </Row>
          )}
          <Row label="">
            <span className="text-xs text-gray-500">
              Use the <em>Start recording</em> button on Meeting Notes.
              Transcription via Groq Whisper.
            </span>
          </Row>
        </Section>
      </div>
    </div>
  );
}

function Section({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) {
  return (
    <section>
      <h2 className="mb-2 text-sm font-semibold uppercase tracking-wide text-gray-500">
        {title}
      </h2>
      <div className="rounded-md border border-gray-200 bg-white">
        <dl className="divide-y divide-gray-100">{children}</dl>
      </div>
    </section>
  );
}

function Row({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex items-center gap-4 px-4 py-2 text-sm">
      <dt className="w-40 shrink-0 text-xs font-medium text-gray-500">
        {label}
      </dt>
      <dd className="min-w-0 flex-1 text-gray-900">{children}</dd>
    </div>
  );
}
