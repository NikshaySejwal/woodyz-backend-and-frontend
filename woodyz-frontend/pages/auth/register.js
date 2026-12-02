// pages/auth/register.js
import { useState } from 'react';
import { useAuth } from '../../context/AuthContext';
import Link from 'next/link';
import Head from 'next/head';
import FormField from '../../components/ui/FormField';
import PasswordInput from '../../components/ui/PasswordInput';

const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export default function Register() {
  const [username, setUsername] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [website, setWebsite] = useState('');
  const [fieldErrors, setFieldErrors] = useState({});
  const [error, setError] = useState('');
  const [success, setSuccess] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const { signup } = useAuth();

  const validate = () => {
    const next = {};
    if (username.trim().length < 3) next.username = 'Username must be at least 3 characters.';
    if (!EMAIL_RE.test(email.trim())) next.email = 'Please enter a valid email address.';
    if (password.length < 8) next.password = 'Password must be at least 8 characters.';
    setFieldErrors(next);
    return Object.keys(next).length === 0;
  };

  const handleRegister = async (e) => {
    e.preventDefault();
    setError('');
    setSuccess('');
    if (!validate()) return;
    setSubmitting(true);
    try {
      const result = await signup(username.trim(), email.trim(), password, website);
      if (result.success) {
        setSuccess('Account created! Redirecting...');
      } else {
        setError(result.error || 'Could not create account. Please try again.');
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <>
      <Head>
        <title>Register | WOODYZ</title>
        <meta name="description" content="Create a WOODYZ account to manage your orders." />
      </Head>

      <section className="py-16 lg:py-24 px-6">
        <div className="max-w-md mx-auto">
          <div className="text-center mb-12">
            <div className="inline-flex items-center justify-center w-20 h-20 bg-sage border-4 border-charcoal rounded-[24px] mb-6 shadow-[6px_6px_0px_0px_#3A322B]">
              <iconify-icon icon="ph:user-plus-bold" class="text-white text-4xl"></iconify-icon>
            </div>
            <h1 className="font-display text-5xl font-black text-3d mb-3">Join the Club!</h1>
            <p className="text-lg font-medium text-charcoal/60">Create your account and start exploring.</p>
          </div>

          <div className="relative">
            <div className="absolute -inset-3 bg-sage rounded-[48px] border-4 border-charcoal rotate-2 -z-10 shadow-[8px_8px_0px_0px_#3A322B]"></div>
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
              <form onSubmit={handleRegister} noValidate className="space-y-6">
                <FormField
                  id="reg-username"
                  label="Username"
                  type="text"
                  placeholder="Choose a username"
                  value={username}
                  error={fieldErrors.username}
                  onChange={(e) => {
                    setUsername(e.target.value);
                    if (fieldErrors.username) setFieldErrors((f) => ({ ...f, username: '' }));
                  }}
                />
                <FormField
                  id="reg-email"
                  label="Email"
                  type="email"
                  placeholder="your@email.com"
                  value={email}
                  error={fieldErrors.email}
                  onChange={(e) => {
                    setEmail(e.target.value);
                    if (fieldErrors.email) setFieldErrors((f) => ({ ...f, email: '' }));
                  }}
                />
                <PasswordInput
                  id="reg-password"
                  label="Password"
                  placeholder="Minimum 8 characters"
                  value={password}
                  error={fieldErrors.password}
                  onChange={(e) => {
                    setPassword(e.target.value);
                    if (fieldErrors.password) setFieldErrors((f) => ({ ...f, password: '' }));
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
                  className="w-full min-h-[48px] btn-pop bg-sage text-white border-4 border-charcoal px-8 py-4 rounded-2xl font-black text-lg uppercase tracking-widest disabled:opacity-50"
                >
                  {submitting ? 'Creating Account...' : 'Create Account'}
                </button>
              </form>
            </div>
          </div>

          <p className="text-center mt-8 font-bold text-charcoal/60">
            Already have an account?{' '}
            <Link href="/auth/login" className="text-cedar font-black hover:underline">
              Login here
            </Link>
          </p>
        </div>
      </section>
    </>
  );
}
