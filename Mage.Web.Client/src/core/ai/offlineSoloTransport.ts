/**
 * 100% Pure-Local Offline Solo Game transport implementing the `Api` + `EventBus` surface
 * consumed by `GameSession` and `MatchStage`, backed directly by `playmat_browser_ai.wasm`
 * running inside the Browser AI Web Worker (zero server connection required).
 */

import { EventBus } from '../rpc/EventBus';
import type { ServerEvent } from '../rpc/RpcClient';
import type { Api } from '../../protocol/generated/api';
import type { CallbackMethodName } from '../../protocol/generated/protocol';
import {
  closeOfflineSoloGame,
  sendOfflineSoloCall,
  startOfflineSoloGame,
  useBrowserAi,
  type LocalSoloStartInput,
} from './browserAiManager';
import { findModel, type ModelQuant } from './catalog';

class LocalEventSource {
  private readonly listeners = new Set<(event: ServerEvent) => void>();
  private messageId = 1;

  onEvent(listener: (event: ServerEvent) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  onSessionStart(): () => void {
    return () => undefined;
  }

  onStatus(): () => void {
    return () => undefined;
  }

  emitRaw(events: Array<{ objectId: string; method: string; data: unknown }>): void {
    for (const raw of events) {
      const event: ServerEvent = {
        method: raw.method as CallbackMethodName,
        objectId: raw.objectId,
        data: raw.data as never,
        messageId: this.messageId++,
      };
      this.listeners.forEach((fn) => fn(event));
    }
  }
}

export interface OfflineSoloHandle {
  gameId: string;
  chatId: string;
  playerId: string;
  api: Api;
  events: EventBus;
  dispose(): Promise<void>;
}

export async function createOfflineSoloTransport(
  input: LocalSoloStartInput,
  modelQuant: ModelQuant = 'q8_0',
): Promise<OfflineSoloHandle> {
  const started = await startOfflineSoloGame(input);
  const source = new LocalEventSource();
  const bus = new EventBus(source);

  const model = findModel(useBrowserAi.getState().catalog, input.modelKey);
  useBrowserAi.getState().setActiveMatchAi({
    modelId: model?.id ?? input.modelKey,
    modelName: model?.name ?? input.aiName,
    version: model?.version ?? 1,
    quant: modelQuant,
    backend: useBrowserAi.getState().activeBackend,
    offline: true,
  });

  const dispatchCall = async (
    call: Parameters<typeof sendOfflineSoloCall>[1],
  ): Promise<boolean> => {
    const res = await sendOfflineSoloCall(started.gameId, call);
    if (res.events?.length) {
      source.emitRaw(res.events);
    }
    return true;
  };

  // Implement the GameSession subset of Api; any unsupported server-only call returns a safe default.
  const localApi = new Proxy({} as Api, {
    get(_target, prop: string) {
      switch (prop) {
        case 'gameJoin':
          return () => dispatchCall({ type: 'join' });
        case 'gameResync':
        case 'gameStateResync':
          return () => dispatchCall({ type: 'resync' });
        case 'sendPlayerUUID':
          return (_gameId: string, value: string | null) => dispatchCall({ type: 'uuid', value });
        case 'sendPlayerBoolean':
          return (_gameId: string, value: boolean) => dispatchCall({ type: 'bool', value });
        case 'sendPlayerString':
          return (_gameId: string, value: string) => dispatchCall({ type: 'str', value });
        case 'sendPlayerInteger':
          return (_gameId: string, value: number) => dispatchCall({ type: 'int', value });
        case 'sendPlayerManaType':
          return (_gameId: string, _playerId: string, value: string) => dispatchCall({ type: 'manaType', value });
        case 'sendPlayerAction':
          return (action: string, _gameId: string, data?: unknown) =>
            dispatchCall({ type: 'action', action, data });
        case 'matchQuit':
          return () => dispatchCall({ type: 'quit' });
        case 'chatFindByGame':
          return async () => started.chatId;
        case 'chatJoin':
        case 'chatLeave':
        case 'chatSendMessage':
          return async () => true;
        case 'gameWatchers':
          return async () => [];
        default:
          return async () => null;
      }
    },
  });

  return {
    gameId: started.gameId,
    chatId: started.chatId,
    playerId: input.humanId,
    api: localApi,
    events: bus,
    async dispose() {
      bus.dispose();
      useBrowserAi.getState().setActiveMatchAi(null);
      await closeOfflineSoloGame(started.gameId);
    },
  };
}
