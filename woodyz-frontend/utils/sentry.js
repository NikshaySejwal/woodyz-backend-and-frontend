// utils/sentry.js
// Environment-gated Sentry client hook.
// Active only when NEXT_PUBLIC_SENTRY_DSN is defined.

const DSN = process.env.NEXT_PUBLIC_SENTRY_DSN;

if (DSN && typeof window !== "undefined") {
  window.addEventListener("error", (event) => {
    captureException(event.error || new Error(event.message));
  });
  window.addEventListener("unhandledrejection", (event) => {
    captureException(
      event.reason instanceof Error
        ? event.reason
        : new Error(String(event.reason))
    );
  });
}

export const captureException = (error) => {
  if (!DSN) return;
  if (typeof window !== "undefined" && window.Sentry?.captureException) {
    window.Sentry.captureException(error);
    return;
  }
  console.error("[Sentry]", error);
};
