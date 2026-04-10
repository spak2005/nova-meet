import { useState, useEffect, useCallback } from 'react';
import { listen } from '@tauri-apps/api/event';
import { toast } from 'sonner';

export type ModalType =
  | 'deviceSettings'
  | 'languageSettings'
  | 'errorAlert'
  | 'chunkDropWarning';

interface ModalState {
  deviceSettings: boolean;
  languageSettings: boolean;
  errorAlert: boolean;
  chunkDropWarning: boolean;
}

interface ModalMessages {
  errorAlert: string;
  chunkDropWarning: string;
}

interface UseModalStateReturn {
  modals: ModalState;
  messages: ModalMessages;
  showModal: (name: ModalType, message?: string) => void;
  hideModal: (name: ModalType) => void;
  hideAllModals: () => void;
}

/**
 * Custom hook for managing all modal state and event listeners.
 *
 * Features:
 * - Unified modal state management
 * - Event listeners for chunk drops and transcription errors
 */
export function useModalState(): UseModalStateReturn {
  const [modals, setModals] = useState<ModalState>({
    deviceSettings: false,
    languageSettings: false,
    errorAlert: false,
    chunkDropWarning: false,
  });

  const [messages, setMessages] = useState<ModalMessages>({
    errorAlert: '',
    chunkDropWarning: '',
  });

  const showModal = useCallback((name: ModalType, message?: string) => {
    setModals(prev => ({ ...prev, [name]: true }));

    if (message && (name === 'errorAlert' || name === 'chunkDropWarning')) {
      setMessages(prev => ({ ...prev, [name]: message }));
    }
  }, []);

  const hideModal = useCallback((name: ModalType) => {
    setModals(prev => ({ ...prev, [name]: false }));

    if (name === 'errorAlert' || name === 'chunkDropWarning') {
      setMessages(prev => ({ ...prev, [name]: '' }));
    }
  }, []);

  const hideAllModals = useCallback(() => {
    setModals({
      deviceSettings: false,
      languageSettings: false,
      errorAlert: false,
      chunkDropWarning: false,
    });
    setMessages({
      errorAlert: '',
      chunkDropWarning: '',
    });
  }, []);

  // Set up chunk drop warning listener
  useEffect(() => {
    let unlistenFn: (() => void) | undefined;

    const setupChunkDropListener = async () => {
      try {
        unlistenFn = await listen<string>('chunk-drop-warning', (event) => {
          showModal('chunkDropWarning', event.payload);
        });
      } catch (error) {
        console.error('Failed to setup chunk drop warning listener:', error);
      }
    };

    setupChunkDropListener();

    return () => {
      if (unlistenFn) {
        unlistenFn();
      }
    };
  }, [showModal]);

  // Set up transcription error listener
  useEffect(() => {
    let unlistenFn: (() => void) | undefined;

    const setupTranscriptionErrorListener = async () => {
      try {
        unlistenFn = await listen<{ error: string, userMessage: string, actionable: boolean }>('transcription-error', (event) => {
          const { userMessage } = event.payload;
          toast.error('Transcription error', {
            description: userMessage,
            duration: 5000,
          });
        });
      } catch (error) {
        console.error('Failed to setup transcription error listener:', error);
      }
    };

    setupTranscriptionErrorListener();

    return () => {
      if (unlistenFn) {
        unlistenFn();
      }
    };
  }, []);

  return {
    modals,
    messages,
    showModal,
    hideModal,
    hideAllModals,
  };
}
