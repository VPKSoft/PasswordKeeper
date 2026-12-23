/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

import { Alert, Button, Modal, Table } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { type Locales, useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import { canWrite } from "../../../misc/DataUtils";
import type { DataEntry, FileOptions } from "../../../types/PasswordEntry";
import type { OpenedEntry } from "../../../utilities/app/Server";
import type { CommonProps } from "../../Types";
import { StyledEntryEditor } from "../EntryEditor";
import { formatTime } from "../server/ServerFields";

/**
 * The props for the {@link OldEntriesPopup} component.
 */
type OldEntriesPopupProps = {
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    /** The entry to show the earlier versions of, or `undefined` to show the deleted entries. */
    entry: DataEntry | undefined;
    /** The categories of the vault. */
    directories: DataEntry[];
    /** The options for the notes. */
    options: FileOptions | undefined;
    /** The current application locale used by the i18next library. */
    locale: Locales;
    /** A value indicating whether to use dark mode with the application. */
    darkMode: boolean;
    /** A value indicating whether the fields without a value are displayed. */
    showEmptyFields: boolean;
    /** Occurs when the user wants to show or hide the fields without a value. */
    onShowEmptyFieldsChanged: (value: boolean) => void;
    /** Gets the earlier versions of the entry, or the deleted entries. */
    load: (entry?: DataEntry) => Promise<OpenedEntry[]>;
    /** Converts an entry for displaying. */
    toDisplayed: (entry: OpenedEntry) => DataEntry;
    /** Saves the entry as the latest version. */
    onRestore: (entry: OpenedEntry) => Promise<void>;
    /** Occurs when the popup is closed. */
    onClose: () => void;
} & CommonProps;

/**
 * A popup component to see and restore earlier versions of an entry or deleted entries.
 * @param param0 The component props: {@link OldEntriesPopupProps}.
 * @returns A component.
 */
const OldEntriesPopup = ({
    className,
    visible,
    entry,
    directories,
    options,
    locale,
    darkMode,
    showEmptyFields,
    onShowEmptyFieldsChanged,
    load,
    toDisplayed,
    onRestore,
    onClose,
}: OldEntriesPopupProps) => {
    const [entries, setEntries] = React.useState<OpenedEntry[]>([]);
    const [selected, setSelected] = React.useState<OpenedEntry>();
    const [busy, error, run] = useServerAction();
    const lv = useLocalize("vault");
    const le = useLocalize("entries");
    const lu = useLocalize("ui");

    React.useEffect(() => {
        let isCurrent = true;
        if (visible) {
            void run(async () => {
                const result = await load(entry);
                if (isCurrent) {
                    setEntries(result);
                }
            });
        }
        // Don't leave the opened entries in the memory
        return () => {
            isCurrent = false;
            setEntries([]);
            setSelected(undefined);
        };
    }, [entry, load, run, visible]);

    const onRestoreClick = React.useCallback(() => {
        if (selected) {
            void run(() => onRestore(selected));
        }
    }, [onRestore, run, selected]);

    const displayed = React.useMemo(() => selected && toDisplayed(selected), [selected, toDisplayed]);
    const directory = directories.find(f => f.vault?.id === selected?.directoryId);
    const canRestore = displayed?.vault?.isDamaged === false && directory !== undefined && canWrite(directory);
    const rowKey = React.useCallback((item: OpenedEntry) => `${item.id}/${item.revision}`, []);

    return (
        <Modal
            title={entry ? lv("historyOf", undefined, { name: entry.name }, false) : lv("deletedEntries")}
            open={visible}
            width={900}
            centered
            footer={null}
            onCancel={onClose}
        >
            <div className={classNames(OldEntriesPopup.name, className)}>
                <p>{lv(entry ? "historyHint" : "deletedEntriesHint")}</p>
                {error && <Alert type="error" showIcon message={error} />}
                <div className="OldEntries-content">
                    <Table<OpenedEntry>
                        className="OldEntries-list"
                        size="small"
                        rowKey={rowKey}
                        loading={busy}
                        dataSource={entries}
                        pagination={false}
                        scroll={{ y: 380 }}
                        locale={{ emptyText: lv(entry ? "noHistory" : "noDeletedEntries") }}
                        rowSelection={{
                            type: "radio",
                            selectedRowKeys: selected ? [rowKey(selected)] : [],
                            onChange: (_, rows) => setSelected(rows[0]),
                        }}
                        onRow={item => ({ onClick: () => setSelected(item) })}
                        columns={[
                            {
                                key: "time",
                                title: lv(entry ? "savedAt" : "deletedAt"),
                                width: 130,
                                render: (_, item) => formatTime((!entry && item.deletedAt) || item.savedAt, locale),
                            },
                            {
                                key: "name",
                                title: le("name"),
                                ellipsis: true,
                                render: (_, item) => toDisplayed(item).name,
                            },
                            ...(entry
                                ? []
                                : [
                                      {
                                          key: "directory",
                                          title: lv("directory"),
                                          ellipsis: true,
                                          render: (_: unknown, item: OpenedEntry) =>
                                              directories.find(f => f.vault?.id === item.directoryId)?.name,
                                      },
                                  ]),
                        ]}
                    />
                    <StyledEntryEditor
                        className="OldEntries-entry"
                        entry={displayed}
                        readOnly
                        visible={displayed !== undefined}
                        hidePasswordTimeout={10}
                        showCopyButton
                        hideQrAuthPopup
                        useHtmlOnNotes={options?.useHtmlOnNotes}
                        defaultUseMarkdown={options?.useMarkdownOnNotes}
                        defaultUseMonospacedFont={options?.useMonospacedFont}
                        locale={locale}
                        darkMode={darkMode}
                        showEmptyFields={showEmptyFields}
                        onShowEmptyFieldsChanged={onShowEmptyFieldsChanged}
                    />
                </div>
                <div className="Popup-ButtonRow">
                    <Button onClick={onRestoreClick} disabled={!canRestore} loading={busy}>
                        {lv("restore")}
                    </Button>
                    <Button onClick={onClose}>{lu("close")}</Button>
                </div>
            </div>
        </Modal>
    );
};

const StyledOldEntriesPopup = styled(OldEntriesPopup)`
    .OldEntries-content {
        display: flex;
        gap: 10px;
        height: 440px;
        margin: 10px 0;
    }
    .OldEntries-list {
        width: 40%;
        cursor: pointer;
    }
    .OldEntries-entry {
        width: 60%;
        min-height: 0px;
        // If everything does not fit, scroll instead of going over the buttons
        overflow-y: auto;
        .EntryNotesEditor-TextArea {
            min-height: 80px;
        }
    }
    .Popup-ButtonRow {
        display: flex;
        justify-content: flex-end;
    }
`;

export { StyledOldEntriesPopup };
