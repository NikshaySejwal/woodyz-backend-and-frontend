import { useState } from "react";
import Link from "next/link";
import FormField from "../../components/ui/FormField";

const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export default function ForgotPassword() {
  const [email, setEmail] = useState("");
  const [website, setWebsite] = useState("");
  const [fieldError, setFieldError] = useState("");
  const [status, setStatus] = useState(null); // { type: 'success' | 'error', text: string }
  const [submitting, setSubmitting] = useState(false);

  const submit = async (e) => {
    e.preventDefault();
    setStatus(null);
    if (!EMAIL_RE.test(email.trim())) {
      setFieldError("Please enter a valid email address.");
      return;
    }
    setFieldError("");
    setSubmitting(true);
    try {
      const res = await fetch(
        `${process.env.NEXT_PUBLIC_API_URL || ""}/api/auth/forgot-password`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ email: email.trim(), website }),
        }
      );
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setStatus({
          type: "success",
          text:
            data.message ||
            "If that email exists, a reset link has been sent. Check your inbox (or backend console in dev mode).",
        });
      } else {
        setStatus({
          type: "error",
          text: data.message || "Unable to send reset link. Please try again.",
        });
      }
    } catch {
      setStatus({ type: "error", text: "Network error – please try again." });
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="min-h-screen flex items-center justify-center bg-cream px-4">
      <div className="w-full max-w-md bg-white border-4 border-charcoal rounded-3xl p-8 shadow-[8px_8px_0px_0px_#3A322B]">
        <h2 className="font-display text-3xl font-black text-charcoal mb-2">
          Forgot Password
        </h2>
        <p className="text-sm text-charcoal/60 mb-6">
          Enter your email and we&apos;ll send you a reset link.
        </p>

        {status && (
          <div
            role={status.type === "error" ? "alert" : "status"}
            className={`mb-4 rounded-xl border-2 p-3 text-sm font-bold ${
              status.type === "error"
                ? "bg-red-100 border-red-500 text-red-700"
                : "bg-green-100 border-green-600 text-green-800"
            }`}
          >
            {status.text}
          </div>
        )}

        <form onSubmit={submit} noValidate className="flex flex-col gap-4">
          <FormField
            id="forgot-email"
            label="Email"
            type="email"
            placeholder="you@example.com"
            value={email}
            error={fieldError}
            onChange={(e) => {
              setEmail(e.target.value);
              if (fieldError) setFieldError("");
            }}
          />
          <input
            type="text"
            name="website"
            value={website}
            onChange={(e) => setWebsite(e.target.value)}
            tabIndex={-1}
            autoComplete="off"
            aria-hidden="true"
            className="hidden"
          />
          {process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && (
            <div
              className="cf-turnstile"
              data-sitekey={process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY}
            />
          )}

          <button
            type="submit"
            disabled={submitting}
            className="min-h-[48px] btn-pop bg-cedar text-white border-2 border-charcoal px-6 py-3 rounded-2xl font-black text-sm uppercase tracking-widest disabled:opacity-50"
          >
            {submitting ? "Sending…" : "Send Reset Link"}
          </button>
        </form>

        <p className="mt-6 text-center text-xs text-charcoal/60">
          <Link href="/auth/login" className="text-cedar font-bold hover:underline">
            Back to login
          </Link>
        </p>
      </div>
    </div>
  );
}
