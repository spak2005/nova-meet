/**
 * Configuration Service
 *
 * Handles all configuration-related Tauri backend calls.
 */

import { invoke } from '@tauri-apps/api/core';

export interface RecordingPreferences {
  preferred_mic_device: string | null;
  preferred_system_device: string | null;
}

export class ConfigService {
  async getRecordingPreferences(): Promise<RecordingPreferences> {
    return invoke<RecordingPreferences>('get_recording_preferences');
  }
}

export const configService = new ConfigService();
