import { useEffect, useState } from 'react';
import axios from 'axios';
import Link from 'next/link';
import Head from 'next/head';
import { useRouter } from 'next/router';
import Seo from '../components/Seo';
import { useCart } from '../context/CartContext';
import { getServerApiBaseUrl, resolveAssetUrl } from '../lib/api';
import { formatCurrency } from '../lib/currency';
import PaginationControls from '../components/ui/PaginationControls';

export default function Products({ products, categories, initialCategory, initialQuery = '', page, totalPages, catalogError }) {
  const router = useRouter();
  const { addToCart } = useCart();
  const [selectedCategory, setSelectedCategory] = useState(initialCategory);
  const [searchQuery, setSearchQuery] = useState(initialQuery);
  const [isRouting, setIsRouting] = useState(false);

  useEffect(() => {
    setSelectedCategory(typeof router.query.category === 'string' ? router.query.category : initialCategory);
    setSearchQuery(typeof router.query.q === 'string' ? router.query.q : initialQuery);
  }, [router.query.category, router.query.q, initialCategory, initialQuery]);

  useEffect(() => {
    const start = () => setIsRouting(true);
    const done = () => setIsRouting(false);
    router.events.on('routeChangeStart', start);
    router.events.on('routeChangeComplete', done);
    router.events.on('routeChangeError', done);
    return () => {
      router.events.off('routeChangeStart', start);
      router.events.off('routeChangeComplete', done);
      router.events.off('routeChangeError', done);
    };
  }, [router.events]);

  const allCategories = ['All', ...new Set([
    ...(categories || []),
    ...(initialCategory !== 'All' ? [initialCategory] : []),
  ])];

  const selectCategory = (category) => {
    setSelectedCategory(category);
    const nextQuery = {};
    if (category !== 'All') nextQuery.category = category;
    if (searchQuery.trim()) nextQuery.q = searchQuery.trim();
    router.replace(
      { pathname: '/products', query: nextQuery },
      undefined,
      { shallow: false }
    );
  };

  const changePage = (nextPage) => {
    const nextQuery = { page: nextPage };
    if (selectedCategory !== 'All') nextQuery.category = selectedCategory;
    if (searchQuery.trim()) nextQuery.q = searchQuery.trim();
    router.push({ pathname: '/products', query: nextQuery });
  };

  return (
    <>
      <Seo
        title="Wooden Toys & Products | WOODYZ"
        description="Browse the wooden toys and products currently listed by WOODYZ."
        path="/products"
      />
      <Head>
        <title>Shop All | WOODYZ</title>
        <meta name="description" content="Browse the wooden toys and products currently listed by WOODYZ." />
      </Head>

      <section className="py-16 px-3 sm:px-6">
        <div className="max-w-7xl mx-auto">
          {/* Page Header */}
          <div className="text-center mb-16">
            <div className="flex items-center justify-center gap-4 mb-4 opacity-50">
              <iconify-icon icon="ph:storefront-bold"></iconify-icon>
              <span className="text-xs font-black uppercase tracking-[0.4em]">Our Full Collection</span>
              <iconify-icon icon="ph:storefront-bold"></iconify-icon>
            </div>
            <h1 className="font-display text-5xl md:text-7xl font-black text-3d mb-6">Product Catalog</h1>
            <p className="text-xl text-charcoal/60 font-medium max-w-2xl mx-auto mb-12">
              Explore the products currently available in our catalog.
            </p>

            {/* Filter Chips */}
            <div className="flex flex-wrap justify-center gap-3">
              {allCategories.map((cat) => (
                <button
                  key={cat}
                  onClick={() => selectCategory(cat)}
                  className={`px-6 py-3 rounded-2xl font-black text-xs uppercase tracking-widest transition-all border-3 border-charcoal ${
                    selectedCategory === cat 
                      ? 'bg-cedar text-white shadow-[4px_4px_0px_0px_#3A322B] -translate-y-1' 
                      : 'bg-white text-charcoal hover:bg-cream'
                  }`}
                >
                  {cat}
                </button>
              ))}
            </div>
          </div>

          {/* Product Grid */}
          {isRouting ? (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-8" aria-busy="true" aria-label="Loading products">
              {[1, 2, 3, 4].map((n) => (
                <div key={n} className="animate-pulse space-y-4">
                  <div className="aspect-square bg-charcoal/10 rounded-[40px] border-4 border-charcoal/10"></div>
                  <div className="h-6 w-2/3 bg-charcoal/10 rounded-xl"></div>
                  <div className="h-4 w-full bg-charcoal/10 rounded-lg"></div>
                </div>
              ))}
            </div>
          ) : catalogError ? (
            <div role="status" className="text-center py-20">
              <h3 className="font-display text-3xl font-black mb-4">Catalog temporarily unavailable</h3>
              <p className="text-lg font-bold text-charcoal/50">{catalogError}</p>
            </div>
          ) : products.length > 0 ? (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-8">
              {products.map((product) => (
                <div
                  key={product.id}
                  className="group flex flex-col bg-white rounded-[40px] border-4 border-charcoal p-4 transition-all duration-200 hover:-translate-y-1.5 hover:shadow-[10px_10px_0px_0px_#3A322B]"
                >
                  <Link href={`/products/${product.id}`} className="block no-underline text-charcoal flex-1">
                    <div className="relative aspect-square bg-cream rounded-[28px] mb-5 overflow-hidden flex items-center justify-center border-2 border-charcoal/10">
                      {product.imageUrl ? (
                        <img
                          src={resolveAssetUrl(product.imageUrl)}
                          alt={`WOODYZ ${product.name}`}
                          width="400"
                          height="400"
                          loading="lazy"
                          decoding="async"
                          className="w-full h-full object-cover transition-transform duration-300 group-hover:scale-110"
                        />
                      ) : (
                        <iconify-icon icon="ph:cube-bold" class="text-6xl text-cedar/30"></iconify-icon>
                      )}
                    </div>
                    <div className="px-1">
                      <h3 className="font-display text-xl font-black mb-1 group-hover:text-cedar transition-colors">{product.name}</h3>
                      <p className="text-sm font-bold text-charcoal/50 mb-3 line-clamp-2">{product.description}</p>
                      <div className="flex items-center justify-between mb-4">
                        <p className="text-lg font-black text-cedar">{formatCurrency(product.price)}</p>
                        {product.category && (
                          <span className="text-[10px] font-black uppercase tracking-widest text-charcoal/40">{product.category}</span>
                        )}
                      </div>
                    </div>
                  </Link>
                  <div className="flex gap-2 pt-2 border-t-2 border-charcoal/10">
                    <Link
                      href={`/products/${product.id}`}
                      className="flex-1 min-h-[44px] flex items-center justify-center rounded-2xl border-2 border-charcoal bg-cream font-black text-[11px] uppercase tracking-widest text-charcoal no-underline hover:bg-maple/30 transition-colors"
                    >
                      View Details
                    </Link>
                    <button
                      type="button"
                      onClick={() => addToCart(product)}
                      className="flex-1 min-h-[44px] btn-pop rounded-2xl border-2 border-charcoal bg-cedar text-white font-black text-[11px] uppercase tracking-widest"
                    >
                      Add to Cart
                    </button>
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <div className="text-center py-20">
              <div className="inline-flex items-center justify-center w-24 h-24 bg-white border-4 border-charcoal rounded-[32px] mb-8 shadow-[8px_8px_0px_0px_#3A322B]">
                <iconify-icon icon="ph:package-bold" class="text-5xl text-cedar"></iconify-icon>
              </div>
              <h3 className="font-display text-3xl font-black mb-4">No Products Found</h3>
              <p className="text-lg font-bold text-charcoal/50 mb-8 max-w-md mx-auto">
                {searchQuery.trim()
                  ? `No products matched "${searchQuery.trim()}".`
                  : selectedCategory !== 'All'
                  ? `We don't have any treasures in "${selectedCategory}" right now.`
                  : "Our artisans are busy crafting new treasures. Check back soon!"}
              </p>
              <button
                onClick={() => {
                  setSearchQuery('');
                  selectCategory('All');
                }}
                className="btn-pop bg-maple text-charcoal border-2 border-charcoal px-10 py-4 rounded-3xl font-black text-lg inline-block"
              >
                Clear Filters
              </button>
            </div>
          )}
          {!catalogError && <PaginationControls page={page} totalPages={totalPages} onPageChange={changePage} />}
        </div>
      </section>
    </>
  );
}

export async function getServerSideProps({ query }) {
  const initialCategory = typeof query.category === 'string' ? query.category : 'All';
  const initialQuery = typeof query.q === 'string' ? query.q : '';
  const page = Number.isInteger(Number(query.page)) && Number(query.page) > 0 ? Number(query.page) : 0;
  const backendUrl = getServerApiBaseUrl();
  if (!backendUrl) {
    return { props: { products: [], categories: [], initialCategory, initialQuery, page, totalPages: 0, catalogError: 'The product service is not configured.' } };
  }

  try {
    const params = { page, size: 24 };
    if (initialCategory !== 'All') params.category = initialCategory;
    if (initialQuery) params.q = initialQuery;
    const [response, categoriesResponse] = await Promise.all([
      axios.get(`${backendUrl}/api/products`, { params }),
      axios.get(`${backendUrl}/api/products/categories`),
    ]);
    return {
      props: {
        products: response.data.items || [],
        categories: categoriesResponse.data || [],
        initialCategory,
        initialQuery,
        page: response.data.page,
        totalPages: response.data.totalPages,
        catalogError: null,
      },
    };
  } catch (error) {
    console.error("Error fetching products in getServerSideProps:", error.message);
    return {
      props: {
        products: [],
        categories: [],
        initialCategory,
        initialQuery,
        page,
        totalPages: 0,
        catalogError: 'Please try again in a few moments.',
      }
    }
  }
}
