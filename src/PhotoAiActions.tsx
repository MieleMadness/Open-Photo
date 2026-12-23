import {invoke} from "@tauri-apps/api/core";
import {useScopedTask} from "./useScopedTask";

type Match = {path: string; score: number};
type Props = {
  root: string;
  path: string;
  disabled: boolean;
  retry: (path: string) => Promise<void>;
  onSelect: (path: string) => void;
};

export function PhotoAiActions({root, path, disabled, retry, onSelect}: Props) {
  const search = useScopedTask<Match[]>(path);
  const indexing = useScopedTask<string>(path);

  return <>
    <button className="secondary-button" disabled={disabled || indexing.busy}
      onClick={() => void indexing.run(async () => {
        await retry(path);
        return "AI indexing will resume for this file when local AI is on.";
      })}>
      Retry AI indexing
    </button>
    <span role="status">{indexing.busy ? "Queuing locally…" : indexing.error || indexing.value}</span>
    <button className="secondary-button" disabled={disabled || search.busy}
      onClick={() => void search.run(() => invoke<Match[]>("ai_find_similar_by_photo", {root, path, limit: 12}))}>
      Find AI-similar photos
    </button>
    <span role="status">{search.busy ? "Searching indexed photos locally…" : search.error ||
      (search.value && `Found ${search.value.length} indexed semantic matches.`)}</span>
    {!!search.value?.length && <div className="folder-list">
      {search.value.map(match => <button className="folder-item" key={match.path} onClick={() => onSelect(match.path)}>
        {Math.round(match.score * 100)}% · {match.path}
      </button>)}
    </div>}
  </>;
}
