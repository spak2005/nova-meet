/**
 * Centralised, validated runtime configuration. Importing this module
 * validates required env vars at boot so the server crashes immediately
 * if something is missing, rather than failing on the first user request.
 */

function required(name: string): string {
  const value = process.env[name];
  if (!value || value.trim() === '') {
    throw new Error(
      `Missing required environment variable: ${name}. ` +
        `Set it in backend/.env for local dev or in the Railway dashboard for production.`,
    );
  }
  return value;
}

function optionalNumber(name: string, fallback: number): number {
  const raw = process.env[name];
  if (!raw) return fallback;
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) {
    throw new Error(`Environment variable ${name} must be a number, got: ${raw}`);
  }
  return parsed;
}

export const config = {
  openaiApiKey: required('OPENAI_API_KEY'),
  port: optionalNumber('PORT', 8787),
  // Shared bearer token the desktop app must send on every /v1/* request.
  // The server aborts if this is missing so we can never accidentally deploy
  // an unauthenticated proxy.
  apiSecret: required('VRA_AGENT_API_SECRET'),
} as const;

export type Config = typeof config;
