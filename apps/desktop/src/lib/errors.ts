import type { ErrorCode } from '@rabbitden/contracts';

/** Expected application failures remain distinct from transport and programming errors. */
export class ApplicationError extends Error {
  readonly kind = 'application';
  readonly code: ErrorCode;
  readonly recordingCode: ErrorCode | null;

  constructor(error: { code: ErrorCode; message: string; recordingCode?: ErrorCode | null }) {
    super(error.message);
    this.name = 'ApplicationError';
    this.code = error.code;
    this.recordingCode = error.recordingCode ?? null;
  }
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  if (
    error &&
    typeof error === 'object' &&
    'message' in error &&
    typeof error.message === 'string'
  ) {
    return error.message;
  }
  return 'Something interrupted the operation. Try again; your source files have not been changed.';
}
