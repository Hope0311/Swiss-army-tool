// OfficeKit module SDK types (API 1). GENERATED from core/sdk/ok.ts by `npm run build:types`: don't edit by hand.
// Add to your tsconfig "include", or reference it:  /// <reference path="./ok.d.ts" />

type CoreError = {
    code: string;
    message: string;
};

type Handler = (payload: any) => void;

type Bytes = Uint8Array;

type FileFilter = {
    name: string;
    extensions: string[];
};

type Repeat = "none" | "daily" | "weekdays" | "weekly" | "monthly" | "yearly";

type ScheduleJob = {
    id: string;
    /** When it is due: milliseconds since 1970 (what `Date.getTime()` gives). */
    at: number;
    repeat?: Repeat;
    /** The original time repeats are counted from. Leave it out unless you moved a repeating job on yourself (it defaults to `at`). */
    anchor?: number;
    /** Plain text. The alert shows it as text, never as HTML. */
    title: string;
    body?: string;
    /** Up to 3 buttons on the alert. Pressing one wakes the module with `schedule.action`. */
    actions?: {
        id: string;
        label: string;
    }[];
    /** Minutes offered as snooze buttons, for example [10, 60]. OfficeKit handles snoozing itself. */
    snooze?: number[];
};

declare const ok: {
    api: number;
    /** Resolves once the core has said hello (events can flow). */
    hello: () => Promise<any>;
    /** Tell the core the module has drawn (used for timing and the watchdog). */
    ready: () => Promise<any>;
    /** Round trip to the core; resolves with the core's clock in ms. */
    ping: () => Promise<number>;
    on(name: string, fn: Handler): () => void;
    off(name: string, fn: Handler): void;
    storage: {
        get: <T = any>(key: string) => Promise<T | null>;
        set: (key: string, value: unknown) => Promise<void>;
        delete: (key: string) => Promise<void>;
        keys: () => Promise<string[]>;
    };
    files: {
        read: {
            (path: string, opts?: {
                as?: "text";
            }): Promise<string>;
            (path: string, opts: {
                as: "bytes";
            }): Promise<Bytes>;
        };
        write: (path: string, data: string | Bytes | ArrayBuffer) => Promise<void>;
        /** `modified` is milliseconds since 1970 (what `Date` takes). */
        list: (path?: string) => Promise<{
            name: string;
            isDir: boolean;
            size: number;
            modified: number;
        }[]>;
        delete: (path: string) => Promise<void>;
        /** Move or rename inside the module's own folder. It never replaces an existing file. */
        move: (from: string, to: string) => Promise<void>;
        pick: (opts?: {
            multiple?: boolean;
            filters?: FileFilter[];
        }) => Promise<{
            handle: string;
            name: string;
            size: number;
        }[]>;
        readPicked: {
            (handle: string, opts?: {
                as?: "bytes";
            }): Promise<Bytes>;
            (handle: string, opts: {
                as: "text";
            }): Promise<string>;
        };
        saveAs: (opts: {
            defaultName?: string;
            filters?: FileFilter[];
        }, data: string | Bytes | ArrayBuffer) => Promise<{
            saved: boolean;
            name?: string;
        }>;
        /** Ask the person for a folder to save results into. `null` if they cancel. The folder can only be saved into, never read. */
        pickFolder: () => Promise<{
            handle: string;
            name: string;
        } | null>;
        /** Save into a folder from `pickFolder`. Never replaces a file: a clash becomes `name (2).ext`. Returns the name it got. */
        saveInto: (folder: string, name: string, data: string | Bytes | ArrayBuffer) => Promise<{
            name: string;
        }>;
    };
    settings: {
        get: <T = any>(key: string) => Promise<T>;
    };
    clipboard: {
        writeText: (text: string) => Promise<void>;
        readText: () => Promise<string>;
        /** Put formatted text (HTML) AND plain text on the clipboard, so pasting into Outlook or Word keeps the formatting. Scripts and event handlers in the HTML are removed. */
        writeHtml: (html: string, text: string) => Promise<void>;
    };
    search: {
        /** `popup`: the id of one of your pop-ups to open (instead of your main page) when the item is chosen. */
        publish: (items: {
            id: string;
            title: string;
            subtitle?: string;
            keywords?: string[];
            popup?: string;
        }[]) => Promise<number>;
    };
    notify: (title: string, body?: string) => Promise<void>;
    /** Show alerts at times you set, even when OfficeKit is in the background or your module isn't open. Needs the `schedule` permission. Only ever your own jobs. */
    schedule: {
        set: (job: ScheduleJob) => Promise<void>;
        cancel: (id: string) => Promise<void>;
        list: () => Promise<(Required<Omit<ScheduleJob, "body">> & {
            body: string;
            snoozed?: number;
        })[]>;
    };
    /** Offer data to other modules (declared in module.json `contributes.shares`), or read what another module offers (listed in module.json `uses`). */
    share: {
        publish: (share: string, rows: Record<string, string>[]) => Promise<number>;
        /** `name` is "module/share", for example "contacts/people". Resolves to [] when that module isn't installed or turned on. */
        get: <T = Record<string, string>>(name: string) => Promise<T[]>;
    };
    os: {
        /** Start an email in the person's email app. One plain address only. Needs the `email` permission. */
        email: (address: string, opts?: {
            subject?: string;
        }) => Promise<void>;
    };
    /** Send an event to this module's OTHER open pages and pop-ups (never to other modules). Receive it with `ok.on(name, ...)`. */
    broadcast: (name: string, data?: unknown) => Promise<void>;
    /** A typed command that ran in a hidden page is finished. OfficeKit closes the page (it does so after 10 seconds anyway). */
    done: () => Promise<void>;
    ui: {
        toast: (text: string) => Promise<void>;
        close: () => Promise<void>;
        /** A number shown next to this module's entry in the sidebar (0 removes it). */
        badge: (count: number) => Promise<void>;
    };
};

interface Window { readonly ok: typeof ok }
