import { useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/router';
import { useAuth } from '../context/AuthContext';
import { useCart } from '../context/CartContext';
import api, { resolveAssetUrl } from '../lib/api';
import { formatCurrency } from '../lib/currency';

const Header = () => {
  const router = useRouter();
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [products, setProducts] = useState([]);
  const [loadingProducts, setLoadingProducts] = useState(false);
  const searchInputRef = useRef(null);
  const searchContainerRef = useRef(null);

  const { user, logout } = useAuth();
  const { cartCount, clearCart } = useCart();

  // Debounce search query (250ms)
  useEffect(() => {
    const timer = setTimeout(() => setDebouncedQuery(searchQuery.trim()), 250);
    return () => clearTimeout(timer);
  }, [searchQuery]);

  // Fetch a small set of search matches instead of loading the full catalog.
  useEffect(() => {
    if (!searchOpen && !mobileMenuOpen) return;
    if (!debouncedQuery) {
      setProducts([]);
      setLoadingProducts(false);
      return;
    }
    let active = true;
    setLoadingProducts(true);
    api
      .get('/api/products', { params: { page: 0, size: 8, q: debouncedQuery } })
      .then((res) => {
        if (active) {
          setProducts(res.data?.items || []);
        }
      })
      .catch(() => {
        if (active) setProducts([]);
      })
      .finally(() => {
        if (active) setLoadingProducts(false);
      });
    return () => {
      active = false;
    };
  }, [searchOpen, mobileMenuOpen, debouncedQuery]);

  // Focus desktop search input when opened
  useEffect(() => {
    if (searchOpen) {
      searchInputRef.current?.focus();
    }
  }, [searchOpen]);

  // Close search & mobile drawer on route change
  useEffect(() => {
    const handleRouteChange = () => {
      setMobileMenuOpen(false);
      setSearchOpen(false);
    };
    router.events.on('routeChangeStart', handleRouteChange);
    return () => router.events.off('routeChangeStart', handleRouteChange);
  }, [router.events]);

  // Close search & mobile drawer on Escape or outside click
  useEffect(() => {
    const onKeyDown = (e) => {
      if (e.key === 'Escape') {
        setMobileMenuOpen(false);
        setSearchOpen(false);
      }
    };
    const onMouseDown = (e) => {
      if (searchOpen && searchContainerRef.current && !searchContainerRef.current.contains(e.target)) {
        setSearchOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    document.addEventListener('mousedown', onMouseDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      document.removeEventListener('mousedown', onMouseDown);
    };
  }, [searchOpen]);

  const matchingProducts = useMemo(() => {
    return debouncedQuery ? products : [];
  }, [products, debouncedQuery]);

  const submitSearch = (e) => {
    e.preventDefault();
    const q = searchQuery.trim();
    setSearchOpen(false);
    setMobileMenuOpen(false);
    router.push(q ? `/products?q=${encodeURIComponent(q)}` : '/products');
  };

  return (
    <header className="sticky top-0 z-40 bg-cream border-b-4 border-charcoal px-4 sm:px-6 lg:px-12 py-4">
      <nav className="max-w-7xl mx-auto flex items-center justify-between gap-4" aria-label="Main navigation">
        {/* Logo */}
        <Link href="/" id="nav-logo-link" className="flex items-center gap-3 group no-underline shrink-0" aria-label="WOODYZ Home">
          <div className="w-12 h-12 bg-cedar border-2 border-charcoal rounded-2xl flex items-center justify-center transform group-hover:rotate-12 transition-transform shadow-[4px_4px_0px_0px_#3A322B]">
            <iconify-icon icon="ph:horse-bold" class="text-white text-3xl"></iconify-icon>
          </div>
          <div className="flex flex-col">
            <span className="font-display text-2xl sm:text-3xl font-black leading-none tracking-tighter text-charcoal">WOODYZ</span>
            <span className="text-[8px] font-bold tracking-[0.3em] uppercase opacity-60">Sustainable Play</span>
          </div>
        </Link>

        {/* Desktop Navigation */}
        <ul className="hidden lg:flex items-center gap-10 font-black text-xs uppercase tracking-widest list-none">
          <li>
            <Link href="/products" id="nav-shop-all" className="hover:text-cedar transition-colors border-b-2 border-transparent hover:border-cedar pb-1 no-underline text-charcoal">
              Shop All
            </Link>
          </li>
          <li>
            <Link href="/#categories" id="nav-categories" className="hover:text-cedar transition-colors border-b-2 border-transparent hover:border-cedar pb-1 no-underline text-charcoal">
              Categories
            </Link>
          </li>
          <li>
            <Link href="/#impact" id="nav-about" className="hover:text-cedar transition-colors border-b-2 border-transparent hover:border-cedar pb-1 no-underline text-charcoal">
              Impact
            </Link>
          </li>
          <li>
            <Link href="/ai" id="nav-journal" className="hover:text-cedar transition-colors border-b-2 border-transparent hover:border-cedar pb-1 no-underline text-charcoal">
              Brand Info
            </Link>
          </li>
          <li>
            <Link href="/manufacturing" id="nav-manufacturing" className="hover:text-cedar transition-colors border-b-2 border-transparent hover:border-cedar pb-1 no-underline text-charcoal">
              Manufacturing
            </Link>
          </li>
        </ul>

        {/* Right Actions */}
        <div className="flex items-center gap-2 sm:gap-4" ref={searchContainerRef}>
          <div className="relative">
            <button
              type="button"
              onClick={() => setSearchOpen((prev) => !prev)}
              className="min-w-[44px] min-h-[44px] flex items-center justify-center hover:bg-charcoal/5 rounded-xl transition-colors text-charcoal"
              aria-label="Search products"
              aria-expanded={searchOpen}
            >
              <iconify-icon icon={searchOpen ? 'ph:x-bold' : 'ph:magnifying-glass-bold'} class="text-xl"></iconify-icon>
            </button>

            {/* Desktop / Tablet Search Dropdown */}
            {searchOpen && (
              <div className="absolute right-0 mt-3 w-[calc(100vw-2rem)] sm:w-96 bg-white border-4 border-charcoal rounded-3xl p-4 shadow-[8px_8px_0px_0px_#3A322B] z-50">
                <form onSubmit={submitSearch} className="flex gap-2">
                  <input
                    ref={searchInputRef}
                    type="search"
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    placeholder="Search wooden toys, blocks..."
                    aria-label="Search products"
                    className="flex-1 min-h-[44px] px-4 py-2 rounded-xl border-2 border-charcoal bg-cream font-bold text-sm text-charcoal focus:outline-none focus:ring-2 focus:ring-cedar"
                  />
                  <button
                    type="submit"
                    className="min-h-[44px] px-4 rounded-xl bg-cedar text-white border-2 border-charcoal font-black text-xs uppercase tracking-widest"
                  >
                    Go
                  </button>
                </form>

                {debouncedQuery && (
                  <div className="mt-3 pt-3 border-t-2 border-charcoal/10">
                    {loadingProducts ? (
                      <p className="text-xs font-bold text-charcoal/50 py-3 text-center">Searching catalog...</p>
                    ) : matchingProducts.length > 0 ? (
                      <div className="space-y-2">
                        {matchingProducts.slice(0, 4).map((product) => (
                          <Link
                            key={product.id}
                            href={`/products/${product.id}`}
                            onClick={() => setSearchOpen(false)}
                            className="flex items-center gap-3 p-2 rounded-2xl hover:bg-cream transition-colors no-underline text-charcoal"
                          >
                            <div className="w-12 h-12 rounded-xl bg-cream border-2 border-charcoal/15 flex items-center justify-center overflow-hidden shrink-0">
                              {product.imageUrl ? (
                                <img
                                  src={resolveAssetUrl(product.imageUrl)}
                                  alt={product.name}
                                  className="w-full h-full object-cover"
                                />
                              ) : (
                                <iconify-icon icon="ph:cube-bold" class="text-xl text-cedar/40"></iconify-icon>
                              )}
                            </div>
                            <div className="flex-1 min-w-0">
                              <p className="font-black text-sm truncate">{product.name}</p>
                              <p className="text-xs font-bold text-cedar">{formatCurrency(product.price)}</p>
                            </div>
                          </Link>
                        ))}
                        <Link
                          href={`/products?q=${encodeURIComponent(debouncedQuery)}`}
                          onClick={() => setSearchOpen(false)}
                          className="block text-center min-h-[44px] leading-[44px] mt-2 rounded-xl bg-maple/30 hover:bg-maple/50 border-2 border-charcoal font-black text-xs uppercase tracking-widest text-charcoal no-underline"
                        >
                          View all {matchingProducts.length} results
                        </Link>
                      </div>
                    ) : (
                      <p className="text-xs font-bold text-charcoal/60 py-4 text-center">
                        No products match &ldquo;{debouncedQuery}&rdquo;.
                      </p>
                    )}
                  </div>
                )}
              </div>
            )}
          </div>

          <Link
            href="/cart"
            className="min-w-[44px] min-h-[44px] flex items-center justify-center hover:bg-charcoal/5 rounded-xl transition-colors relative no-underline text-charcoal"
            aria-label={`Shopping cart, ${cartCount} items`}
          >
            <iconify-icon icon="ph:shopping-bag-bold" class="text-xl"></iconify-icon>
            {cartCount > 0 && (
              <span className="absolute top-0 right-0 bg-maple border-2 border-charcoal w-5 h-5 rounded-full flex items-center justify-center text-[10px] font-black">
                {cartCount}
              </span>
            )}
          </Link>

          {user ? (
            <div className="hidden sm:flex items-center gap-3">
              <Link href="/profile" className="flex items-center gap-2 min-h-[44px] px-2 hover:text-cedar transition-colors no-underline text-charcoal">
                <div className="w-8 h-8 bg-maple rounded-lg border-2 border-charcoal flex items-center justify-center text-white text-xs font-black">
                  {user.username?.charAt(0)?.toUpperCase() || '?'}
                </div>
                <span className="font-bold text-[10px] uppercase tracking-widest">
                  {user.username || 'Explorer'}
                </span>
              </Link>
              <button
                onClick={() => {
                  clearCart();
                  logout();
                }}
                className="min-h-[44px] btn-pop bg-white text-charcoal border-2 border-charcoal px-4 py-2 rounded-xl font-black text-[10px] uppercase tracking-widest"
              >
                Logout
              </button>
            </div>
          ) : (
            <Link
              href="/auth/login"
              id="nav-cta-btn"
              className="hidden sm:flex items-center min-h-[44px] btn-pop bg-cedar text-white border-2 border-charcoal px-6 py-2 rounded-2xl font-black text-xs uppercase tracking-widest no-underline"
            >
              Join Club
            </Link>
          )}

          {/* Mobile Menu Toggle */}
          <button
            type="button"
            className="lg:hidden min-w-[44px] min-h-[44px] flex items-center justify-center hover:bg-charcoal/5 rounded-xl transition-colors"
            onClick={() => setMobileMenuOpen(true)}
            aria-label="Open menu"
            aria-expanded={mobileMenuOpen}
          >
            <iconify-icon icon="ph:list-bold" class="text-2xl"></iconify-icon>
          </button>
        </div>
      </nav>

      {/* Mobile Slide-Over Drawer */}
      {mobileMenuOpen && (
        <div className="fixed inset-0 z-50 lg:hidden" role="dialog" aria-modal="true" aria-label="Mobile navigation">
          <div
            className="absolute inset-0 bg-charcoal/50 backdrop-blur-sm"
            onClick={() => setMobileMenuOpen(false)}
          />
          <div className="absolute right-0 top-0 bottom-0 w-80 max-w-[85vw] bg-cream border-l-4 border-charcoal p-6 flex flex-col gap-6 overflow-y-auto shadow-[-8px_0px_0px_0px_#3A322B]">
            <div className="flex items-center justify-between">
              <span className="font-display text-2xl font-black text-charcoal">Menu</span>
              <button
                type="button"
                onClick={() => setMobileMenuOpen(false)}
                aria-label="Close menu"
                className="min-w-[44px] min-h-[44px] flex items-center justify-center bg-white border-2 border-charcoal rounded-xl"
              >
                <iconify-icon icon="ph:x-bold" class="text-xl"></iconify-icon>
              </button>
            </div>

            <form onSubmit={submitSearch} className="flex gap-2">
              <input
                type="search"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search toys..."
                aria-label="Search products"
                className="flex-1 min-h-[44px] px-4 py-2 rounded-xl border-2 border-charcoal bg-white font-bold text-sm text-charcoal"
              />
              <button
                type="submit"
                className="min-h-[44px] px-4 rounded-xl bg-cedar text-white border-2 border-charcoal font-black text-xs uppercase tracking-widest"
              >
                Go
              </button>
            </form>

            <ul className="flex flex-col gap-2 font-black text-sm uppercase tracking-widest list-none p-0 m-0">
              <li>
                <Link href="/products" className="flex items-center min-h-[44px] px-3 rounded-xl hover:bg-white text-charcoal no-underline" onClick={() => setMobileMenuOpen(false)}>
                  Shop All
                </Link>
              </li>
              <li>
                <Link href="/#categories" className="flex items-center min-h-[44px] px-3 rounded-xl hover:bg-white text-charcoal no-underline" onClick={() => setMobileMenuOpen(false)}>
                  Categories
                </Link>
              </li>
              <li>
                <Link href="/#impact" className="flex items-center min-h-[44px] px-3 rounded-xl hover:bg-white text-charcoal no-underline" onClick={() => setMobileMenuOpen(false)}>
                  Impact
                </Link>
              </li>
              <li>
                <Link href="/ai" className="flex items-center min-h-[44px] px-3 rounded-xl hover:bg-white text-charcoal no-underline" onClick={() => setMobileMenuOpen(false)}>
                  Brand Info
                </Link>
              </li>
              <li>
                <Link href="/manufacturing" className="flex items-center min-h-[44px] px-3 rounded-xl hover:bg-white text-charcoal no-underline" onClick={() => setMobileMenuOpen(false)}>
                  Manufacturing
                </Link>
              </li>
              <li>
                <Link href="/cart" className="flex items-center justify-between min-h-[44px] px-3 rounded-xl hover:bg-white text-charcoal no-underline" onClick={() => setMobileMenuOpen(false)}>
                  <span>Cart</span>
                  <span className="bg-maple border-2 border-charcoal px-2.5 py-0.5 rounded-full text-xs">{cartCount}</span>
                </Link>
              </li>
            </ul>

            <div className="mt-auto pt-4 border-t-2 border-charcoal/10 flex flex-col gap-3">
              {user ? (
                <>
                  <Link
                    href="/profile"
                    onClick={() => setMobileMenuOpen(false)}
                    className="flex items-center justify-center min-h-[44px] bg-white text-charcoal border-2 border-charcoal rounded-2xl font-black text-xs uppercase tracking-widest no-underline"
                  >
                    Account ({user.username})
                  </Link>
                  <button
                    type="button"
                    onClick={() => {
                      clearCart();
                      logout();
                      setMobileMenuOpen(false);
                    }}
                    className="min-h-[44px] bg-charcoal text-white border-2 border-charcoal rounded-2xl font-black text-xs uppercase tracking-widest"
                  >
                    Logout
                  </button>
                </>
              ) : (
                <>
                  <Link
                    href="/auth/login"
                    onClick={() => setMobileMenuOpen(false)}
                    className="flex items-center justify-center min-h-[44px] bg-cedar text-white border-2 border-charcoal rounded-2xl font-black text-xs uppercase tracking-widest no-underline"
                  >
                    Log In
                  </Link>
                  <Link
                    href="/auth/register"
                    onClick={() => setMobileMenuOpen(false)}
                    className="flex items-center justify-center min-h-[44px] bg-white text-charcoal border-2 border-charcoal rounded-2xl font-black text-xs uppercase tracking-widest no-underline"
                  >
                    Join Club
                  </Link>
                </>
              )}
            </div>
          </div>
        </div>
      )}
    </header>
  );
};

export default Header;
