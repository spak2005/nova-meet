import OpenAI from 'openai';

import { config } from '../config.js';

/**
 * Hardcoded for v0. The whole product is opinionated about which model to use;
 * users do not configure this and the desktop app has no awareness of it.
 */
export const FOLLOWUP_MODEL = 'gpt-5.4-mini';

/**
 * Singleton OpenAI client. Constructed lazily so importing this module does
 * not throw if the API key is unset (config.ts already guards for that on
 * server boot, but tests may import this without booting the server).
 */
let client: OpenAI | null = null;

export function getOpenAIClient(): OpenAI {
  if (!client) {
    client = new OpenAI({ apiKey: config.openaiApiKey });
  }
  return client;
}
