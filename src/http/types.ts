import type { SavedRequest } from '../projects/types';
/** Whether API and token requests accept invalid TLS certificates. */
export type CertificatePolicy = 'verify' | 'ignoreLocalhost' | 'ignoreAll';
export interface ExecutionScope {
  handle: string;
  environment: string | null;
  revision: string;
  projectRevision: string;
  collectionId: string | null;
  collectionRevision: string | null;
}
export interface ExecutionInput {
  request: SavedRequest;
  scope: ExecutionScope | null;
  timeoutMs: number;
  saveResponse: boolean;
}
export interface RequestHeader {
  name: string;
  value: string;
  source: 'manual' | 'authentication' | 'automatic';
}
export interface ExecutionResult {
  requestHeaders?: RequestHeader[];
  outcome: 'response' | 'cancelled' | 'timeout' | 'networkError' | 'invalidRequest' | 'saveError';
  status: number | null;
  elapsedMs: number | null;
  headers: { name: string; value: string }[];
  byteCount: number;
  text: string | null;
  jsonText: string | null;
  contentKind: 'empty' | 'text' | 'json' | 'binary';
  truncated: boolean;
  saved: boolean;
  message: string | null;
  tokenStatus?: import('../auth/types').TokenStatus;
  historyWarning?: string;
  /** Image or PDF body for the Preview tab; `data` is null above the 20 MiB preview limit. */
  media?: ResponseMedia;
}
export interface ResponseMedia {
  mime: string;
  data: string | null;
}
