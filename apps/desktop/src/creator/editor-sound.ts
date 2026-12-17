/** The editor's sound: the Rust core plays it and tells where it is. */
import { Channel, invoke } from "@tauri-apps/api/core";
import { type CoreMessage, coreAudio } from "@uk/editor";

export const editorSound = () =>
  coreAudio({
    invoke: (command, args) => invoke(command, args),
    channel: (listener) => {
      const channel = new Channel<CoreMessage>();
      channel.onmessage = listener;
      return channel;
    },
  });
