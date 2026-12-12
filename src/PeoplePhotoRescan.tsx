import {useEffect, useRef, useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {trackProjectWork} from "./projectSession";
import {flushSettings} from "./userData";

type Props = {
  root: string;
  path: string;
  workspaceId: string;
  sourceVersion: string;
  device: "auto" | "cpu";
  onRecovered: () => Promise<void>;
};
type RescanResult = {
  indexed_images: number;
  existing_faces: number;
  faces: number;
  errors: string[];
};

export function PeoplePhotoRescan({root, path, workspaceId, sourceVersion, device, onRecovered}: Props) {
  const inFlight = useRef(false);
  const mounted = useRef(true);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  async function rescan() {
    if (inFlight.current) return;
    inFlight.current = true;
    setBusy(true);
    setMessage("Checking this photo for distant faces…");
    await trackProjectWork(async () => {
      try {
        await flushSettings(["openphoto.activeWorkspace", "openphoto.workspaces", "openphoto.ai.optin"]);
        if (!mounted.current) return;
        const result = await invoke<RescanResult>("ai_index_faces_batch", {
          root, paths: [path], device, rescan: {workspaceId, sourceVersion, findAdditional: true},
        });
        if (result.errors.length) {
          setMessage(result.errors[0]);
        } else if (!result.indexed_images) {
          setMessage("People needs a current result for this photo. Wait for indexing to finish and try again.");
        } else if (result.faces === 0) {
          setMessage(result.existing_faces
            ? "No additional faces found. Existing faces are unchanged."
            : "No faces found in the higher-resolution scan.");
        } else {
          const noun = result.faces === 1 ? "face" : "faces";
          const description = result.existing_faces ? "additional " + noun : noun;
          setMessage(`Found ${result.faces} ${description}. See the suggestions in People.`);
          await onRecovered();
        }
      } catch (error) {
        setMessage(String(error));
      } finally {
        inFlight.current = false;
        setBusy(false);
      }
    });
  }

  return <>
    <button type="button" className="secondary-button" disabled={busy} onClick={() => void rescan()}>
      {busy ? "Rescanning faces…" : "Rescan for faces"}
    </button>
    <span role="status">{message}</span>
  </>;
}
