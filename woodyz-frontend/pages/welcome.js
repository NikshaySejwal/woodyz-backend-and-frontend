import Link from "next/link";

export default function Welcome() {
  return (
    <div className="min-h-screen flex items-center justify-center bg-cream px-4">
      <div className="w-full max-w-lg bg-white border-4 border-charcoal rounded-3xl p-10 shadow-[8px_8px_0px_0px_#3A322B] text-center">
        <div className="w-20 h-20 bg-cedar border-2 border-charcoal rounded-2xl flex items-center justify-center mx-auto mb-6 shadow-[4px_4px_0px_0px_#3A322B]">
          <span className="text-4xl">🎉</span>
        </div>

        <h1 className="font-display text-4xl font-black text-charcoal mb-3">
          Welcome to WOODYZ!
        </h1>
        <p className="text-charcoal/70 mb-8 text-lg">
          Your account has been created successfully. You&apos;re all set to
          explore our collection of sustainable wooden toys.
        </p>

        <div className="flex flex-col sm:flex-row gap-4 justify-center">
          <Link
            href="/products"
            className="btn-pop bg-cedar text-white border-2 border-charcoal px-8 py-3 rounded-2xl font-black text-sm uppercase tracking-widest no-underline"
          >
            Browse Products
          </Link>
          <Link
            href="/profile"
            className="btn-pop bg-white text-charcoal border-2 border-charcoal px-8 py-3 rounded-2xl font-black text-sm uppercase tracking-widest no-underline"
          >
            Complete Profile
          </Link>
        </div>
      </div>
    </div>
  );
}
