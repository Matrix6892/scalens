export class BridgeError extends Error {
  readonly code: string;
  readonly nextAction: string;
  readonly details?: Record<string, unknown>;

  constructor(
    code: string,
    message: string,
    nextAction: string,
    details?: Record<string, unknown>,
  ) {
    super(message);
    this.name = "BridgeError";
    this.code = code;
    this.nextAction = nextAction;
    this.details = details;
  }
}

export function actionableError(error: unknown): Record<string, unknown> {
  if (error instanceof BridgeError) {
    return {
      ok: false,
      error: {
        code: error.code,
        message: error.message,
        next_action: error.nextAction,
        ...(error.details ? { details: error.details } : {}),
      },
    };
  }

  const message = error instanceof Error ? error.message : String(error);
  return {
    ok: false,
    error: {
      code: "internal_error",
      message,
      next_action:
        "Inspect the local MCP server log and retry only after the underlying error is understood.",
    },
  };
}
