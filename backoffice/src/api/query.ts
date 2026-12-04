/**
 * TanStack Query hooks of the administration (Solid Query 6, Solid 2).
 *
 * With Solid 2, Solid Query makes `query.data` an **async** read: reading it while the query has no data
 * suspends the reader into the nearest `<Loading>` boundary (first load, and forever for a disabled query),
 * and an error without data throws to the nearest `<Errored>`. The screens of this application are written
 * the other way (inline spinner on `isPending`, inline message on `isError`, `<Show when={q.data}>`), so the
 * hooks below return the same result with a **non-suspending** `data`: `undefined` until the query has a value
 * to show (success, or a failed refetch that keeps the previous data), then the value itself.
 *
 * Always create queries through `useQuery` / `useInfiniteQuery` from this module (never from
 * `@tanstack/solid-query` directly). Options are an accessor: freeze the parameters there (docs/BACKOFFICE.md).
 */
import {
  type DefaultError,
  type InfiniteData,
  type QueryClient,
  type QueryKey,
  type UndefinedInitialDataInfiniteOptions,
  type UndefinedInitialDataOptions,
  type UseInfiniteQueryResult,
  type UseQueryResult,
  useInfiniteQuery as solidUseInfiniteQuery,
  useQuery as solidUseQuery,
} from "@tanstack/solid-query";

interface DataResult {
  readonly data: unknown;
  readonly isSuccess: boolean;
  readonly isRefetchError: boolean;
}

/** A query result whose `data` is `undefined` until there is a value to show (it never suspends). */
export type NonSuspending<R extends DataResult> = Omit<R, "data"> & { readonly data: R["data"] | undefined };

/** `true` when reading `q.data` returns a value instead of suspending or throwing. */
export function hasData(q: DataResult): boolean {
  return q.isSuccess || q.isRefetchError;
}

/** Same result, with a `data` that never suspends (see the module comment). */
function nonSuspending<R extends DataResult>(result: R): NonSuspending<R> {
  return new Proxy(result, {
    get(target, key, receiver) {
      if (key === "data") return hasData(target) ? target.data : undefined;
      return Reflect.get(target, key, receiver) as unknown;
    },
  });
}

export function useQuery<TQueryFnData = unknown, TError = DefaultError, TData = TQueryFnData, TQueryKey extends QueryKey = QueryKey>(
  options: UndefinedInitialDataOptions<TQueryFnData, TError, TData, TQueryKey>,
  queryClient?: () => QueryClient,
): NonSuspending<UseQueryResult<TData, TError>> {
  return nonSuspending(solidUseQuery(options, queryClient));
}

export function useInfiniteQuery<
  TQueryFnData,
  TError = DefaultError,
  TData = InfiniteData<TQueryFnData>,
  TQueryKey extends QueryKey = QueryKey,
  TPageParam = unknown,
>(
  options: UndefinedInitialDataInfiniteOptions<TQueryFnData, TError, TData, TQueryKey, TPageParam>,
  queryClient?: () => QueryClient,
): NonSuspending<UseInfiniteQueryResult<TData, TError>> {
  return nonSuspending(solidUseInfiniteQuery(options, queryClient));
}
