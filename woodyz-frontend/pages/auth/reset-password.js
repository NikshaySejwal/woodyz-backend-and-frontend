import { useState } from "react";
import { useRouter } from "next/router";
import Link from "next/link";
import PasswordInput from "../../components/ui/PasswordInput";

export default function ResetPassword() {
  const router = useRouter();
  const { token } = router.query;
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [fieldErrors, setFieldErrors] = useState({});
  const [msg, setMsg] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [success, setSuccess] = useState(false);

  const submit = async (e) => {
    e.preventDefault();
    const next = {};
    if (password.length < 8) {
      next.password = "Password must be at least 8 characters.";
    }
    if (password !== confirmPassword) {
      next.confirmPassword = "Passwords do not match.";
    }
    setFieldErrors(next);
    if (Object.keys(next).length > 0) return;

    setSubmitting(true);
    setMsg("");
    try {
      const res = await fetch(
        `${process.env.NEXT_PUBLIC_API_URL || ""}/api/auth/reset-password`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ token, newPassword: password }),
        }
      );
      const data = await res.json().catch(() => ({}));
      if (res.ok) {
        setSuccess(true);
        setMsg("Password reset successfully! Redirecting to login…");
        setTimeout(() => router.push("/auth/login"), 2000);
      } else {
        setMsg(data.message || "Invalid or expired token.");
      }
    } catch {
      setMsg("Network error – please try again.");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="min-h-screen flex items-center justify-center bg-cream px-4">
      <div className="w-full max-w-md bg-white border-4 border-charcoal rounded-3xl p-8 shadow-[8px_8px_0px_0px_#3A322B]">
        <h2 className="font-display text-3xl font-black text-charcoal mb-2">
          Reset Password
        </h2>

        {!token ? (
          <p role="alert" className="text-sm font-bold text-red-600 mt-4">
            Missing token – please use the link from your email.
          </p>
        ) : success ? (
          <p role="status" className="text-sm font-bold text-green-800 bg-green-100 border-2 border-green-600 rounded-xl p-3 mt-4">
            {msg}
          </p>
        ) : (
          <>
            <p className="text-sm text-charcoal/60 mb-6">
              Enter your new password below.
            </p>

            {msg && (
              <p role="alert" className="mb-4 text-sm font-bold text-red-700 bg-red-100 border-2 border-red-500 rounded-xl p-3">
                {msg}
              </p>
            )}

            <form onSubmit={submit} noValidate className="flex flex-col gap-4">
              <PasswordInput
                id="reset-new-password"
                label="New Password"
                placeholder="Minimum 8 characters"
                value={password}
                error={fieldErrors.password}
                onChange={(e) => {
                  setPassword(e.target.value);
                  if (fieldErrors.password) setFieldErrors((f) => ({ ...f, password: "" }));
                }}
              />

              <PasswordInput
                id="reset-confirm-password"
                label="Confirm Password"
                placeholder="Re-enter your password"
                value={confirmPassword}
                error={fieldErrors.confirmPassword}
                onChange={(e) => {
                  setConfirmPassword(e.target.value);
                  if (fieldErrors.confirmPassword) setFieldErrors((f) => ({ ...f, confirmPassword: "" }));
                }}
              />

              <button
                type="submit"
                disabled={submitting}
                className="min-h-[48px] btn-pop bg-cedar text-white border-2 border-charcoal px-6 py-3 rounded-2xl font-black text-sm uppercase tracking-widest disabled:opacity-50"
              >
                {submitting ? "Resetting…" : "Reset Password"}
              </button>
            </form>
          </>
        )}

        <p className="mt-6 text-center text-xs text-charcoal/60">
          <Link href="/auth/login" className="text-cedar font-bold hover:underline">
            Back to login
          </Link>
        </p>
      </div>
    </div>
  );
}
