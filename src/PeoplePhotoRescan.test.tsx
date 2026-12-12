import {act, cleanup, fireEvent, render, screen, waitFor} from "@testing-library/react";
import {afterEach, expect, it, vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";
import {PeoplePhotoRescan} from "./PeoplePhotoRescan";

vi.mock("@tauri-apps/api/core", () => ({invoke: vi.fn()}));
vi.mock("./userData", () => ({flushSettings: vi.fn(async () => {})}));

const photo = {
  root: "C:/Pictures",
  path: "C:/Pictures/Group.jpg",
  workspaceId: "family",
  sourceVersion: "current-source",
  device: "cpu" as const,
};

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

it("rescans just the selected photo and keeps the control busy through the response", async () => {
  const onRecovered = vi.fn(async () => {});
  let finish!: (result: {indexed_images: number; faces: number; errors: string[]}) => void;
  vi.mocked(invoke).mockImplementation(() => new Promise(resolve => {
    finish = resolve;
  }));
  render(<PeoplePhotoRescan {...photo} onRecovered={onRecovered} />);
  const button = screen.getByRole("button", {name: "Rescan for faces"});
  fireEvent.click(button);
  fireEvent.click(button);
  await waitFor(() => expect(invoke).toHaveBeenCalledTimes(1));
  expect((button as HTMLButtonElement).disabled).toBe(true);
  expect(flushSettings).toHaveBeenCalledWith(["openphoto.activeWorkspace", "openphoto.workspaces", "openphoto.ai.optin"]);
  expect(invoke).toHaveBeenCalledWith("ai_index_faces_batch", {
    root: photo.root,
    paths: [photo.path],
    device: photo.device,
    rescan: {workspaceId: photo.workspaceId, sourceVersion: photo.sourceVersion, findAdditional: true},
  });
  await act(async () => finish({indexed_images: 1, faces: 5, errors: []}));
  expect(screen.getByRole("status").textContent).toContain("Found 5 faces");
  expect(onRecovered).toHaveBeenCalledTimes(1);
});

it("explains why a rescan was skipped before refreshing People", async () => {
  const onRecovered = vi.fn(async () => {});
  vi.mocked(invoke).mockResolvedValue({indexed_images: 0, faces: 0, errors: []});
  render(<PeoplePhotoRescan {...photo} onRecovered={onRecovered} />);
  fireEvent.click(screen.getByRole("button", {name: "Rescan for faces"}));
  await waitFor(() => expect(screen.getByRole("status").textContent).toContain("needs a current result"));
  expect(onRecovered).not.toHaveBeenCalled();
});

it("reports only the additions to an indexed group and refreshes People once", async () => {
  const onRecovered = vi.fn(async () => {});
  vi.mocked(invoke).mockResolvedValueOnce({indexed_images: 1, existing_faces: 42, faces: 1, errors: []});
  render(<PeoplePhotoRescan {...photo} onRecovered={onRecovered} />);
  fireEvent.click(screen.getByRole("button", {name: "Rescan for faces"}));
  await waitFor(() => expect(screen.getByRole("status").textContent).toContain("Found 1 additional face."));
  expect(onRecovered).toHaveBeenCalledTimes(1);
});

it("keeps the existing group when a repeat scan finds no additions", async () => {
  const onRecovered = vi.fn(async () => {});
  vi.mocked(invoke).mockResolvedValueOnce({indexed_images: 1, existing_faces: 43, faces: 0, errors: []});
  render(<PeoplePhotoRescan {...photo} onRecovered={onRecovered} />);
  fireEvent.click(screen.getByRole("button", {name: "Rescan for faces"}));
  await waitFor(() => expect(screen.getByRole("status").textContent).toContain("No additional faces found"));
  expect(onRecovered).not.toHaveBeenCalled();
});

it("drops a rescan that was still waiting for saved settings when the viewer closed", async () => {
  let saved!: () => void;
  vi.mocked(flushSettings).mockReturnValueOnce(new Promise(resolve => { saved = resolve; }));
  const view = render(<PeoplePhotoRescan {...photo} onRecovered={vi.fn(async () => {})} />);
  fireEvent.click(screen.getByRole("button", {name: "Rescan for faces"}));
  view.unmount();
  await act(async () => saved());
  expect(invoke).not.toHaveBeenCalled();
});
