import { useMemo, useState } from 'react';

export default function DataTable({
  columns,
  rows = [],
  rowKey = 'id',
  loading = false,
  error = '',
  onRetry,
  emptyMessage = 'No records found.',
  searchPlaceholder = 'Search this list…',
  filters = [],
  bulkActions = [],
  pagination,
}) {
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState({ key: '', direction: 'asc' });
  const [selected, setSelected] = useState([]);
  const [localPage, setLocalPage] = useState(0);
  const [pageSize, setPageSize] = useState(10);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return rows.filter((row) => {
      const matchesSearch = !needle || columns.some((column) => {
        const value = column.searchValue ? column.searchValue(row) : row[column.key];
        return String(value ?? '').toLowerCase().includes(needle);
      });
      return matchesSearch && filters.every((filter) => !filter.value || filter.matches(row, filter.value));
    });
  }, [columns, filters, query, rows]);

  const sorted = useMemo(() => {
    if (!sort.key) return filtered;
    const column = columns.find((item) => item.key === sort.key);
    if (!column) return filtered;
    return [...filtered].sort((a, b) => {
      const left = column.sortValue ? column.sortValue(a) : a[sort.key];
      const right = column.sortValue ? column.sortValue(b) : b[sort.key];
      const comparison = String(left ?? '').localeCompare(String(right ?? ''), undefined, { numeric: true, sensitivity: 'base' });
      return sort.direction === 'asc' ? comparison : -comparison;
    });
  }, [columns, filtered, sort]);

  const page = pagination?.page ?? localPage;
  const totalPages = pagination?.totalPages ?? Math.max(1, Math.ceil(sorted.length / pageSize));
  const pageRows = pagination ? sorted : sorted.slice(page * pageSize, (page + 1) * pageSize);
  const visibleKeys = pageRows.map((row) => row[rowKey]);
  const allVisibleSelected = visibleKeys.length > 0 && visibleKeys.every((id) => selected.includes(id));

  const changeSort = (key) => setSort((current) => current.key === key
    ? { key, direction: current.direction === 'asc' ? 'desc' : 'asc' }
    : { key, direction: 'asc' });

  const changePage = (next) => {
    if (pagination?.onPageChange) pagination.onPageChange(next);
    else setLocalPage(next);
  };

  const selectVisible = (checked) => setSelected((current) => {
    const rest = current.filter((id) => !visibleKeys.includes(id));
    return checked ? [...rest, ...visibleKeys] : rest;
  });

  const selectedRows = rows.filter((row) => selected.includes(row[rowKey]));

  return (
    <section className="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm">
      <div className="flex flex-col gap-3 border-b border-slate-100 p-4 lg:flex-row lg:items-center">
        <label className="flex min-w-0 flex-1 items-center gap-2 rounded-xl border border-slate-200 px-3 py-2 text-sm text-slate-400 focus-within:border-slate-400">
          <iconify-icon icon="ph:magnifying-glass-bold" class="text-lg" />
          <input value={query} onChange={(event) => { setQuery(event.target.value); setLocalPage(0); }} placeholder={searchPlaceholder} className="min-w-0 flex-1 bg-transparent text-slate-800 outline-none placeholder:text-slate-400" />
        </label>
        {filters.map((filter) => (
          <label key={filter.key} className="flex items-center gap-2 text-xs font-semibold text-slate-500">
            <span className="sr-only">{filter.label}</span>
            <select aria-label={filter.label} value={filter.value} onChange={(event) => filter.onChange(event.target.value)} className="rounded-xl border border-slate-200 bg-white px-3 py-2 text-sm text-slate-700">
              <option value="">{filter.label}: All</option>
              {filter.options.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
            </select>
          </label>
        ))}
        {!!selectedRows.length && !!bulkActions.length && (
          <div className="flex items-center gap-2">
            <span className="text-xs text-slate-500">{selectedRows.length} selected</span>
            {bulkActions.map((action) => <button key={action.label} type="button" onClick={() => action.onClick(selectedRows)} className="rounded-lg border border-slate-200 px-3 py-2 text-xs font-bold text-slate-700 hover:bg-slate-50">{action.label}</button>)}
          </div>
        )}
      </div>
      {error ? (
        <div role="alert" className="p-10 text-center">
          <p className="font-bold text-slate-800">Could not load records</p>
          <p className="mt-1 text-sm text-slate-500">{error}</p>
          {onRetry && <button type="button" onClick={onRetry} className="mt-4 rounded-lg bg-slate-900 px-4 py-2 text-sm font-bold text-white hover:bg-slate-700">Try again</button>}
        </div>
      ) : (
        <>
          <div className="overflow-x-auto">
            <table className="w-full min-w-[640px] border-collapse text-left text-sm">
              <thead className="bg-slate-50 text-[11px] uppercase tracking-wider text-slate-500">
                <tr>
                  {bulkActions.length > 0 && <th className="w-12 px-4 py-3"><input type="checkbox" aria-label="Select visible records" checked={allVisibleSelected} onChange={(event) => selectVisible(event.target.checked)} /></th>}
                  {columns.map((column) => <th key={column.key} className="px-4 py-3 font-bold">
                    {column.sortable === false ? column.label : <button type="button" onClick={() => changeSort(column.key)} className="inline-flex items-center gap-1 font-bold hover:text-slate-900">{column.label}{sort.key === column.key && <span aria-hidden="true">{sort.direction === 'asc' ? '↑' : '↓'}</span>}</button>}
                  </th>)}
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {loading ? Array.from({ length: 5 }, (_, index) => <tr key={index}>{bulkActions.length > 0 && <td className="px-4 py-5"><div className="h-4 w-4 animate-pulse rounded bg-slate-100" /></td>}{columns.map((column) => <td key={column.key} className="px-4 py-5"><div className="h-4 animate-pulse rounded bg-slate-100" /></td>)}</tr>)
                  : pageRows.map((row) => <tr key={row[rowKey]} className="hover:bg-slate-50/70">
                    {bulkActions.length > 0 && <td className="px-4 py-4"><input type="checkbox" aria-label={`Select record ${row[rowKey]}`} checked={selected.includes(row[rowKey])} onChange={(event) => setSelected((current) => event.target.checked ? [...current, row[rowKey]] : current.filter((id) => id !== row[rowKey]))} /></td>}
                    {columns.map((column) => <td key={column.key} className="px-4 py-4 text-slate-700">{column.render ? column.render(row) : row[column.key]}</td>)}
                  </tr>)}
                {!loading && pageRows.length === 0 && <tr><td colSpan={columns.length + (bulkActions.length ? 1 : 0)} className="px-4 py-14 text-center text-sm text-slate-500">{emptyMessage}</td></tr>}
              </tbody>
            </table>
          </div>
          <footer className="flex flex-col gap-3 border-t border-slate-100 px-4 py-3 text-xs text-slate-500 sm:flex-row sm:items-center sm:justify-between">
            <p>{pagination?.totalElements ?? filtered.length} records</p>
            <div className="flex items-center gap-3">
              {!pagination && <label className="flex items-center gap-2">Rows <select aria-label="Rows per page" value={pageSize} onChange={(event) => { setPageSize(Number(event.target.value)); setLocalPage(0); }} className="rounded border border-slate-200 bg-white px-2 py-1"><option>10</option><option>25</option><option>50</option></select></label>}
              <button type="button" disabled={page <= 0} onClick={() => changePage(page - 1)} className="rounded-lg border border-slate-200 px-3 py-1.5 font-bold disabled:opacity-40">Previous</button>
              <span>Page {page + 1} of {totalPages}</span>
              <button type="button" disabled={page + 1 >= totalPages} onClick={() => changePage(page + 1)} className="rounded-lg border border-slate-200 px-3 py-1.5 font-bold disabled:opacity-40">Next</button>
            </div>
          </footer>
        </>
      )}
    </section>
  );
}
