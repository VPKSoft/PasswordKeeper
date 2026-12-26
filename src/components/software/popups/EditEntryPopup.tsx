/*
MIT License

Copyright (c) 2024 Petteri Kautonen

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

import { Button, type InputRef, Modal, Select } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { type Locales, useLocalize } from "../../../I18n";
import { canWrite } from "../../../misc/DataUtils";
import { changeType, entryTypes, getEntryType, getPasskeys } from "../../../misc/EntryTypes";
import { ModifyType } from "../../../types/Enums";
import type { DataEntry } from "../../../types/PasswordEntry";
import type { CommonProps } from "../../Types";
import { darkModeMenuBackground, lightModeMenuBackground } from "../../app/AntdConstants";
import { StyledEntryEditor } from "../EntryEditor";
import { PasskeyWaitNotice, type WaitedPasskey } from "../PasskeyWaitNotice";

/**
 * The props for the {@link EditEntryPopup} component.
 */
type EditEntryPopupProps = {
    /** The currently active entry. */
    entry: DataEntry | undefined;
    /** The edit mode of the {@link entry} */
    mode: ModifyType;
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    /** The directories of the vault to choose from. */
    directories: DataEntry[];
    /** A value indicating whether the entry is being saved. */
    busy?: boolean;
    /** All the tags contained within the current file. */
    allTags?: string[];
    /** A value indicating whether to use Markdown by default in the notes editor. */
    defaultUseMarkdown?: boolean;
    /** A value indicating whether to use monospaced font by default in the notes editor. */
    defaultUseMonospacedFont?: boolean;
    /** A value indicating whether to use HTML rich text on notes. */
    useHtmlOnNotes: boolean | undefined;
    /** The current application locale used by the i18next library. */
    locale: Locales;
    /** A value indicating whether to use dark mode with the application. */
    darkMode: boolean;
    /** A value indicating whether to display the sites where the browser extension can fill in a login. */
    showSites?: boolean;
    /** The new passkey in the entry that a page waits for. */
    waitedPasskey?: WaitedPasskey;
    /** Occurs when the popup has been closed. */
    onClose: (userAccepted: boolean, entry?: DataEntry | undefined) => void;
} & CommonProps;

/** Only the fields scroll, so that the buttons are always visible. */
const bodyStyle: React.CSSProperties = { display: "flex", flexDirection: "column", overflow: "hidden" };

/**
 * A popup component to edit an existing entry or add a new entry.
 * @param param0 The component props: {@link EditEntryPopupProps}.
 * @returns A component.
 */
const EditEntryPopup = ({
    className, //
    entry,
    mode,
    visible,
    directories,
    busy = false,
    allTags,
    defaultUseMarkdown,
    defaultUseMonospacedFont,
    useHtmlOnNotes,
    locale,
    darkMode,
    showSites,
    waitedPasskey,
    onClose,
}: EditEntryPopupProps) => {
    const [entryInternal, setEntryInternal] = React.useState<DataEntry | undefined>();

    const focusTextBoxRef = React.useRef<InputRef>(null);

    const le = useLocalize("entries");
    const lu = useLocalize("ui");
    const lv = useLocalize("vault");
    const lh = useLocalize("sharing");

    // Memoize the title for the popup based on the mode.
    const title = React.useMemo(
        () =>
            mode === ModifyType.New
                ? le("newEntry", "New entry")
                : le("modifyEntry", "Modify entry: {{entry.name}}", { entry }, false),
        [entry, le, mode]
    );

    // Set the internal state entry.
    React.useEffect(() => {
        setEntryInternal(entry);
    }, [entry]);

    // After the component has been shown, focus the entry editor text box.
    const popupShown = React.useCallback(() => {
        focusTextBoxRef.current?.focus();
    }, []);

    // The OK button was clicked.
    const onOkClick = React.useCallback(() => {
        onClose(true, entryInternal);
    }, [entryInternal, onClose]);

    const onDirectoryChanged = React.useCallback((parentId: number) => {
        setEntryInternal(current => current && { ...current, parentId });
    }, []);

    // The names of the types. One that only a newer version of the app knows can be kept.
    const type = getEntryType(entryInternal);
    const typeOptions = React.useMemo(
        () =>
            [...new Set([...entryTypes.map(f => f.type), type])].map(value => ({
                value,
                label: le(`type_${value}`, value),
            })),
        [le, type]
    );

    const onTypeChanged = React.useCallback((value: string) => {
        setEntryInternal(current => current && changeType(current, value));
    }, []);

    // The Cancel button was clicked.
    const onCancelClick = React.useCallback(() => {
        onClose(false);
    }, [onClose]);

    const afterOpenChange = React.useCallback(
        (open: boolean) => {
            if (open) {
                popupShown();
            }
        },
        [popupShown]
    );

    return (
        <Modal //
            title={title}
            open={visible}
            width={600}
            centered
            footer={null}
            onCancel={onCancelClick}
            afterOpenChange={afterOpenChange}
            styles={{ body: bodyStyle }}
        >
            <div className={classNames(EditEntryPopup.name, className)}>
                <div className="Popup-directory">
                    <span>{lv("directory")}</span>
                    <Select
                        value={entryInternal?.parentId}
                        onChange={onDirectoryChanged}
                        options={directories
                            .filter(f => (!f.vault?.isDamaged && canWrite(f)) || f.id === entryInternal?.parentId)
                            .map(f => ({
                                value: f.id,
                                // Nobody should share a password by accident
                                label: f.vault?.isShared ? lh("sharedOption", undefined, f, false) : f.name,
                            }))
                            .sort((a, b) => a.label.localeCompare(b.label, locale))}
                        showSearch
                        optionFilterProp="label"
                    />
                    <span>{le("type")}</span>
                    <Select
                        value={type}
                        onChange={onTypeChanged}
                        options={typeOptions}
                        aria-label={le("type")}
                        disabled={entryInternal === undefined}
                    />
                    {mode === ModifyType.Edit && entryInternal?.parentId !== entry?.parentId && (
                        <span>{lv("movedHint")}</span>
                    )}
                </div>
                {/* The user can also remove the passkey here */}
                {waitedPasskey && getPasskeys(entryInternal).some(({ id }) => id === waitedPasskey.id) && (
                    <PasskeyWaitNotice key={waitedPasskey.id} passkey={waitedPasskey} />
                )}
                <StyledEntryEditor //
                    className="Popup-entryEditor"
                    entry={entryInternal}
                    readOnly={false}
                    onEntryChanged={setEntryInternal}
                    showGeneratePassword={true}
                    nameTextBoxRef={focusTextBoxRef}
                    hideQrAuthPopup={!visible}
                    allTags={allTags}
                    showQrViewButton={false}
                    defaultUseMarkdown={defaultUseMarkdown}
                    defaultUseMonospacedFont={defaultUseMonospacedFont}
                    useHtmlOnNotes={useHtmlOnNotes}
                    locale={locale}
                    darkMode={darkMode}
                    showSites={showSites}
                />
                <div className="Popup-ButtonRow">
                    <Button //
                        onClick={onOkClick}
                        loading={busy}
                    >
                        {lu("ok")}
                    </Button>
                    <Button //
                        onClick={onCancelClick}
                    >
                        {lu("cancel")}
                    </Button>
                </div>
            </div>
        </Modal>
    );
};

const StyledEditEntryPopup = styled(EditEntryPopup)`
    display: flex;
    flex-direction: column;
    min-height: 0;
    background-color: ${props => (props.darkMode ? darkModeMenuBackground : lightModeMenuBackground)};
    .Popup-entryEditor {
        min-height: 0;
        overflow-y: auto;
        /* Room for the focus borders of the fields */
        padding: 2px;
        > * {
            flex-shrink: 0;
        }
        .EntryNotesEditor-TextArea {
            min-height: 140px;
        }
    }
    .PasskeyWaitNotice {
        margin-bottom: 6px;
    }
    .Popup-directory {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 10px;
        margin-bottom: 6px;
        .ant-select {
            width: 220px;
        }
    }
    .Popup-ButtonRow {
        display: flex;
        width: 100%;
        flex-direction: row;
        justify-content: flex-end;
        margin-top: 6px;
    }
`;

export { StyledEditEntryPopup };
