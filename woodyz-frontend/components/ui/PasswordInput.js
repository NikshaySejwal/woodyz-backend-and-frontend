import { useState } from 'react';

/**
 * Accessible password input with show/hide eye toggle button.
 */
export default function PasswordInput({
  id,
  label,
  value,
  onChange,
  error,
  placeholder = 'Enter your password',
  className = '',
  ...inputProps
}) {
  const [visible, setVisible] = useState(false);

  return (
    <div>
      {label && (
        <label
          htmlFor={id}
          className="block text-xs font-black uppercase tracking-widest mb-2 text-charcoal/60"
        >
          {label}
        </label>
      )}
      <div className="relative">
        <input
          id={id}
          type={visible ? 'text' : 'password'}
          value={value}
          onChange={onChange}
          placeholder={placeholder}
          aria-invalid={Boolean(error)}
          className={`w-full px-6 py-4 pr-14 rounded-2xl border-3 bg-cream font-bold text-charcoal focus:outline-none focus:ring-4 focus:ring-cedar/30 transition-all ${
            error ? 'border-red-500' : 'border-charcoal'
          } ${className}`}
          {...inputProps}
        />
        <button
          type="button"
          onClick={() => setVisible((prev) => !prev)}
          aria-label={visible ? 'Hide password' : 'Show password'}
          aria-pressed={visible}
          className="absolute right-3 top-1/2 -translate-y-1/2 min-w-[40px] min-h-[40px] flex items-center justify-center rounded-xl text-charcoal/60 hover:text-charcoal hover:bg-charcoal/5 transition-colors"
        >
          <iconify-icon
            icon={visible ? 'ph:eye-slash-bold' : 'ph:eye-bold'}
            class="text-xl"
          ></iconify-icon>
        </button>
      </div>
      {error && (
        <p role="alert" className="mt-2 text-xs font-bold text-red-600">
          {error}
        </p>
      )}
    </div>
  );
}
