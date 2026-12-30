// pages/auth/login.js
import { useState } from 'react';
import { useAuth } from '../../context/AuthContext';
import Link from 'next/link';
import Head from 'next/head';
import FormField from '../../components/ui/FormField';
import PasswordInput from '../../components/ui/PasswordInput';

export default function Login() {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [fieldErrors, setFieldErrors] = useState({});
  const [error, setError] = useState('');
  const [success, setSuccess] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const { login } = useAuth();

  const validate = () => {
    const next = {};
    if (!username.trim()) next.username = 'Please enter your username.';
    if (!password) next.password = 'Please enter your password.';
    setFieldErrors(next);
    return Object.keys(next).length === 0;
  };

  const handleLogin = async (e) => {
    e.preventDefault();
    setError('');
    setSuccess('');
    if (!validate()) return;
    setSubmitting(true);
    try {
      const result = await login(username.trim(), password);
      if (result.success) {
        setSuccess('Logged in! Redirecting...');
      } else {
        setError(result.error || 'Invalid username or password.');
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <>
      <Head>
        <title>Login | WOODYZ</title>
        <meta name="description" content="Log into your WOODYZ account to manage your orders." />
      </Head>

      <section className="py-16 lg:py-24 px-6">
        <div className="max-w-md mx-auto">
          <div className="text-center mb-12">
            <div className="inline-flex items-center justify-center w-20 h-20 bg-cedar border-4 border-charcoal rounded-[24px] mb-6 shadow-[6px_6px_0px_0px_#3A322B]">
              <iconify-icon icon="ph:user-bold" class="text-white text-4xl"></iconify-icon>
            </div>
            <h1 className="font-display text-5xl font-black text-3d mb-3">Welcome Back!</h1>
            <p className="text-lg font-medium text-charcoal/60">Log in to continue your WOODYZ journey.</p>
          </div>

          <div className="relative">
            <div className="absolute -inset-3 bg-maple rounded-[48px] border-4 border-charcoal -rotate-2 -z-10 shadow-[8px_8px_0px_0px_#3A322B]"></div>
            <div className="bg-white border-4 border-charcoal rounded-[40px] p-8 sm:p-10">
              {error && (
                <div role="alert" className="mb-6 p-4 bg-red-100 border-2 border-red-500 text-red-700 rounded-xl font-bold text-sm">
                  {error}
                </div>
              )}
              {success && (
                <div role="status" className="mb-6 p-4 bg-green-100 border-2 border-green-600 text-green-800 rounded-xl font-bold text-sm">
                  {success}
                </div>
              )}
              <form onSubmit={handleLogin} noValidate className="space-y-6">
                <FormField
                  id="login-username"
                  label="Username"
                  type="text"
                  placeholder="Enter your username"
                  value={username}
                  error={fieldErrors.username}
                  onChange={(e) => {
                    setUsername(e.target.value);
                    if (fieldErrors.username) setFieldErrors((f) => ({ ...f, username: '' }));
                  }}
                />
                <PasswordInput
                  id="login-password"
                  label="Password"
                  autoComplete="current-password"
                  value={password}
                  error={fieldErrors.password}
                  onChange={(e) => {
                    setPassword(e.target.value);
                    if (fieldErrors.password) setFieldErrors((f) => ({ ...f, password: '' }));
                  }}
                />
                <button
                  type="submit"
                  disabled={submitting}
                  className="w-full min-h-[48px] btn-pop bg-cedar text-white border-4 border-charcoal px-8 py-4 rounded-2xl font-black text-lg uppercase tracking-widest disabled:opacity-50"
                >
                  {submitting ? 'Logging In...' : 'Log In'}
                </button>
              </form>
              <p className="mt-5 text-center font-bold text-charcoal/60">
                Don&apos;t have an account?{' '}
                <Link href="/auth/register" className="text-cedar font-black hover:underline">
                  Register here
                </Link>
              </p>
            </div>
          </div>

          <p className="text-center mt-6">
            <Link href="/auth/forgot-password" className="text-cedar font-bold hover:underline text-sm">
              Forgot your password?
            </Link>
          </p>
        </div>
      </section>
    </>
  );
}
