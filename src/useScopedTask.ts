import {useLayoutEffect, useMemo, useState} from "react";

/** A reply owns one request in one visit to a library scope, including its errors and busy state. */
export function useScopedTask<T>(scope: string) {
  // Returning to A after visiting B must not revive A's cancelled request or its state.
  const owner = useMemo(() => ({scope, request: 0, mounted: false}), [scope]);
  const [state, setState] = useState<{owner: typeof owner; value: T | null; busy: boolean; error: string}>({
    owner, value: null, busy: false, error: "",
  });
  useLayoutEffect(() => {
    owner.mounted = true;
    return () => {
      owner.mounted = false;
      owner.request++;
    };
  }, [owner]);

  function reset() {
    if (!owner.mounted) return;
    owner.request++;
    setState({owner, value: null, busy: false, error: ""});
  }

  async function run(work: (isCurrent: () => boolean) => Promise<T>) {
    if (!owner.mounted) return;
    const request = ++owner.request;
    const current = () => owner.mounted && owner.request === request;
    setState({owner, value: null, busy: true, error: ""});
    try {
      const value = await work(current);
      if (current()) setState({owner, value, busy: false, error: ""});
    } catch (error) {
      if (current()) setState({owner, value: null, busy: false, error: String(error)});
    }
  }

  const active = state.owner === owner;
  return {value: active ? state.value : null, busy: active && state.busy, error: active ? state.error : "", run, reset};
}
