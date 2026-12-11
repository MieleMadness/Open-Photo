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
          root, paths: [path], device, rescan: {workspaceId, sourceVersion},
        });
        if (result.errors.length) {
          setMessage(result.errors[0]);
        } else if (!result.indexed_images) {
          setMessage("Rescan is available after People indexes this version of the photo and finds zero faces.");
        } else if (result.faces === 0) {
          setMessage("No faces found in the higher-resolution scan.");
        } else {
          setMessage(`Found ${result.faces} ${result.faces === 1 ? "face" : "faces"}. See the suggestions in People.`);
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
