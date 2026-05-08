import { invoke } from "@tauri-apps/api/core";
import type { ChatResponse, Message } from "../types/chat";
import type { MemoryHit, MemoryRow } from "../types/memory";

export async function ping(): Promise<string> {
  return invoke<string>("ping");
}

export async function llmConfiguredProviders(): Promise<string[]> {
  return invoke<string[]>("llm_configured_providers");
}

export async function memoryConfigured(): Promise<boolean> {
  return invoke<boolean>("memory_configured");
}

export interface AudioDeviceInfo {
  host: string;
  device_name: string | null;
  sample_rate: number | null;
  channels: number | null;
  sample_format: string | null;
  error: string | null;
}

export async function audioProbe(): Promise<AudioDeviceInfo> {
  return invoke<AudioDeviceInfo>("audio_probe");
}

export interface ChatCompleteOptions {
  messages: Message[];
  systemPrompt?: string;
  temperature?: number;
  maxTokens?: number;
}

export async function chatComplete(
  opts: ChatCompleteOptions,
): Promise<ChatResponse> {
  return invoke<ChatResponse>("chat_complete", {
    messages: opts.messages,
    systemPrompt: opts.systemPrompt,
    temperature: opts.temperature,
    maxTokens: opts.maxTokens,
  });
}

export async function indexMemory(
  userId: string,
  memory: MemoryRow,
): Promise<void> {
  return invoke<void>("index_memory", { userId, memory });
}

export interface SearchMemoryOptions {
  userId: string;
  query: string;
  threshold?: number;
  limit?: number;
}

export async function searchMemory(
  opts: SearchMemoryOptions,
): Promise<MemoryHit[]> {
  return invoke<MemoryHit[]>("search_memory", {
    userId: opts.userId,
    query: opts.query,
    threshold: opts.threshold,
    limit: opts.limit,
  });
}
