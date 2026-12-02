/**
 * Reusable form field with label + styled input/textarea/select + optional inline error.
 */
export default function FormField({
  label,
  id,
  type = 'text',
  className = '',
  error,
  children, // For <select> options
  ...inputProps
}) {
  const baseClasses = `w-full px-6 py-4 rounded-2xl border-3 bg-cream font-bold focus:outline-none focus:ring-4 focus:ring-cedar/30 transition-all ${
    error ? 'border-red-500' : 'border-charcoal'
  }`;
  const combined = `${baseClasses} ${className}`;

  const renderInput = () => {
    if (type === 'textarea') {
      const { type: _t, ...textareaProps } = inputProps;
      return <textarea id={id} aria-invalid={Boolean(error)} className={combined} {...textareaProps} />;
    }
    if (type === 'select') {
      return (
        <select id={id} aria-invalid={Boolean(error)} className={`${combined} appearance-none`} {...inputProps}>
          {children}
        </select>
      );
    }
    return <input id={id} type={type} aria-invalid={Boolean(error)} className={combined} {...inputProps} />;
  };

  return (
    <div>
      {label && (
        <label
          htmlFor={id}
          className="block text-xs font-black uppercase tracking-widest mb-2 opacity-60"
        >
          {label}
        </label>
      )}
      {renderInput()}
      {error && (
        <p role="alert" className="mt-2 text-xs font-bold text-red-600">
          {error}
        </p>
      )}
    </div>
  );
}
