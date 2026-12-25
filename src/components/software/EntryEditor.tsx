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

import { faMagnifyingGlass, faPen, faPlus, faQrcode } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";
import { Button, Checkbox, Input, type InputRef, Tooltip } from "antd";
import type { CheckboxChangeEvent } from "antd/es/checkbox";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { type Locales, useLocalize } from "../../I18n";
import {
    addCustomField,
    addSite,
    changeCustomField,
    changeSite,
    getCustomFields,
    getEntryType,
    getFieldValue,
    getFields,
    getPasskeys,
    getSites,
    loginType,
    removePasskey,
    setFieldValue,
} from "../../misc/EntryTypes";
import type { CustomField, DataEntry, Site } from "../../types/PasswordEntry";
import type { CommonProps } from "../Types";
import { darkModeMenuBackground, lightModeMenuBackground } from "../app/AntdConstants";
import { DisplayQrCodePopupStyled } from "../reusable/DisplayQrCodePopup";
import { TwoFactorAuthCodeGeneratorStyled } from "../reusable/TwoFactorAuthCodeGenerator";
import { StyledPasswordTextBox } from "../reusable/inputs/PasswordTextBox";
import { TagBox } from "../reusable/inputs/TagBox";
import { CustomFieldRow } from "./CustomFieldRow";
import { EntryNotesEditorStyled } from "./EntryNotesEditor";
import { EntryPasskeysRow } from "./EntryPasskeysRow";
import { EntrySitesRow } from "./EntrySitesRow";
import { StyledAEntryNotesEditorPopup } from "./popups/EntryNotesEditorPopup";
import { QrCodeInputPopupStyled } from "./popups/QrCodeInputPopup";

/**
 * The props for the {@link EntryEditor} component.
 */
type EntryEditorProps = {
    /** The current {@link DataEntry} value which is an item, NOT a category. */
    entry?: DataEntry | null;
    /** A value indicating whether the editor is in read-only mode. E.g. display item mode. */
    readOnly?: boolean;
    /** A value indicating whether this popup is visible. */
    visible?: boolean;
    /** A value in seconds the password editor should hide the password. */
    hidePasswordTimeout?: number;
    /** A value indicating whether the password generate button is visible. */
    showGeneratePassword?: boolean;
    /** A value indicating whether the copy password to clipboard is visible. */
    showCopyButton?: boolean;
    /** A ref to the item name text box. */
    nameTextBoxRef?: React.RefObject<InputRef | null>;
    /** A value indicating if the 2FA QR-code popup should be hidden. */
    hideQrAuthPopup: boolean;
    /** All the tags contained within the current file. */
    allTags?: string[];
    /** A value indicating whether the QR code view popup button should be displayed. */
    showQrViewButton?: boolean;
    /** A value indicating whether to use Markdown by default in the notes editor. */
    defaultUseMarkdown?: boolean;
    /** A value indicating whether to use monospaced font by default in the notes editor. */
    defaultUseMonospacedFont?: boolean;
    /** The current application locale used by the i18next library. */
    locale: Locales;
    /** A value indicating whether to use HTML rich text on notes. */
    useHtmlOnNotes: boolean | undefined;
    /** A value indicating whether to use dark mode with the application. */
    darkMode: boolean;
    /** A value indicating whether to display the sites where the browser extension can fill in a login. */
    showSites?: boolean;
    /** A value indicating whether the fields without a value are displayed in read-only mode. The default value is `true`. */
    showEmptyFields?: boolean;
    /** Occurs when the user wants to show or hide the fields without a value. */
    onShowEmptyFieldsChanged?: (value: boolean) => void;
    /**
     * Occurs when the {@link entry} prop value has been changed. The component itself is stateless.
     * @param {DataEntry} entry The value of the changed item entry.
     * @returns {void} void.
     */
    onEntryChanged?: (entry: DataEntry) => void;
} & CommonProps;

/**
 * A component to either display or edit items. NOT categories.
 * @param param0 The component props: {@link EntryEditorProps}.
 * @returns A component.
 */
const EntryEditor = ({
    className, //
    entry,
    readOnly = true,
    visible = true,
    hidePasswordTimeout,
    showGeneratePassword,
    showCopyButton = false,
    nameTextBoxRef,
    hideQrAuthPopup,
    showQrViewButton = true,
    allTags,
    defaultUseMarkdown,
    defaultUseMonospacedFont,
    useHtmlOnNotes,
    locale,
    darkMode,
    showSites = false,
    showEmptyFields = true,
    onShowEmptyFieldsChanged,
    onEntryChanged,
}: EntryEditorProps) => {
    const [qrCodeVisible, setQrCodeVisible] = React.useState(false);
    const [qrCodePopupVisible, setQrCodePopupVisible] = React.useState(false);
    const [noteEditorOpen, setNoteEditorOpen] = React.useState(false);

    const le = useLocalize("entries");
    const lu = useLocalize("ui");

    // The 2F2 authentication code was changed. Update the data.
    const qrCodePopupClose = React.useCallback(
        (userAccepted: boolean, otpAuthKey?: string | undefined) => {
            if (userAccepted && otpAuthKey && entry) {
                const newValue: DataEntry = { ...entry, otpAuthKey: otpAuthKey };
                onEntryChanged?.(newValue);
                setQrCodeVisible(false);
            } else {
                setQrCodeVisible(false);
            }
        },
        [entry, onEntryChanged]
    );

    // The QR code popup was closed so hide it.
    const qrCodePopupDisplayClose = React.useCallback(() => {
        setQrCodePopupVisible(false);
    }, []);

    // The item name was changed.
    const onNameChanged = React.useCallback(
        (e: React.ChangeEvent<HTMLInputElement>) => {
            if (entry && !readOnly) {
                onEntryChanged?.({ ...entry, name: e.target.value });
            }
        },
        [entry, onEntryChanged, readOnly]
    );

    // The value of a field of the type was changed.
    const onFieldChanged = React.useCallback(
        (key: string, value: string) => {
            if (entry && !readOnly) {
                onEntryChanged?.(setFieldValue(entry, key, value));
            }
        },
        [entry, onEntryChanged, readOnly]
    );

    // A field added by the user was changed, or removed if there are no changes.
    const onCustomFieldChanged = React.useCallback(
        (id: number, changes?: Partial<CustomField>) => {
            if (entry && !readOnly) {
                onEntryChanged?.(changeCustomField(entry, id, changes));
            }
        },
        [entry, onEntryChanged, readOnly]
    );

    const onAddFieldClick = React.useCallback(() => {
        if (entry && !readOnly) {
            onEntryChanged?.(addCustomField(entry));
        }
    }, [entry, onEntryChanged, readOnly]);

    // A site was changed, or removed if there are no changes.
    const onSiteChanged = React.useCallback(
        (index: number, changes?: Partial<Site>) => {
            if (entry && !readOnly) {
                onEntryChanged?.(changeSite(entry, index, changes));
            }
        },
        [entry, onEntryChanged, readOnly]
    );

    const onSiteAdded = React.useCallback(
        (address: string) => {
            if (entry && !readOnly) {
                onEntryChanged?.(addSite(entry, address));
            }
        },
        [entry, onEntryChanged, readOnly]
    );

    const onPasskeyRemoved = React.useCallback(
        (index: number) => {
            if (entry && !readOnly) {
                onEntryChanged?.(removePasskey(entry, index));
            }
        },
        [entry, onEntryChanged, readOnly]
    );

    // The use markdown flag value changed. Update the value.
    const onUseMarkdownChanged = React.useCallback(
        (e: CheckboxChangeEvent) => {
            if (entry) {
                onEntryChanged?.({ ...entry, useMarkdown: e.target.checked });
            }
        },
        [entry, onEntryChanged]
    );

    const onMonospacedFontChanged = React.useCallback(
        (e: CheckboxChangeEvent) => {
            if (entry) {
                onEntryChanged?.({ ...entry, useMonospacedFont: e.target.checked });
            }
        },
        [entry, onEntryChanged]
    );

    const monoSpacedFont = React.useMemo(() => {
        return entry?.useMonospacedFont ?? defaultUseMonospacedFont ?? false;
    }, [defaultUseMonospacedFont, entry?.useMonospacedFont]);

    // The markdown editor value changed, set the notes value.
    const setMarkDown = React.useCallback(
        (value: string | undefined) => {
            if (entry) {
                onEntryChanged?.({ ...entry, notes: value });
            }
        },
        [entry, onEntryChanged]
    );

    // Update the changed tag(s) to the entry and report any removed items.
    const onTagsValueChanged = React.useCallback(
        (values: string[]) => {
            const value: string[] = values;

            // Update the entry.
            if (entry) {
                const newTags = value.join("|");
                const newValue: DataEntry = { ...entry, tags: newTags };
                onEntryChanged?.(newValue);
            }
        },
        [entry, onEntryChanged]
    );

    const readQrCodeClick = React.useCallback(() => {
        setQrCodeVisible(true);
    }, []);

    // Display the QR code view popup.
    const displayQrCodeClick = React.useCallback(() => {
        setQrCodePopupVisible(true);
    }, []);

    // Memoize the current file-wide tags usable in entry tag box.
    const tags = React.useMemo(() => {
        const result = entry?.tags?.split("|") ?? undefined;
        if (result?.length === 1 && result[0] === "") {
            return;
        }
        return result;
    }, [entry?.tags]);

    // A call back to open the separate notes editor upon user interaction.
    const editNotesClick = React.useCallback(() => {
        setNoteEditorOpen(true);
    }, []);

    // A callback to close the separate notes editor based on the user interaction
    // and possibly update the note value.
    const onNotesEditorClose = React.useCallback(
        (userAccepted: boolean, notes?: string | undefined) => {
            if (userAccepted) {
                setMarkDown(notes);
            }
            setNoteEditorOpen(false);
        },
        [setMarkDown]
    );

    // Memoize the disabled value for the view QR code button.
    const displayQrCodeDisabled = React.useMemo(
        () => !(entry?.otpAuthKey ?? "").startsWith("otpauth"),
        [entry?.otpAuthKey]
    );

    // Only what is displayed can be made shorter, as an empty field is needed for filling it in.
    const hidesEmpty = readOnly && !showEmptyFields;
    const fields = getFields(entry, !readOnly).filter(f => !hidesEmpty || getFieldValue(entry, f.key) !== "");
    const customFields = getCustomFields(entry).filter(f => !hidesEmpty || f.value !== "");
    const type = getEntryType(entry);

    return (
        <>
            {visible && (
                <div className={classNames(EntryEditor.name, className)}>
                    {readOnly && (
                        <div className="EntryEditor-header">
                            <span className="EntryEditor-type">{entry && le(`type_${type}`, type)}</span>
                            {onShowEmptyFieldsChanged && (
                                <Checkbox
                                    className="EntryEditor-showEmpty"
                                    checked={showEmptyFields}
                                    onChange={e => onShowEmptyFieldsChanged(e.target.checked)}
                                >
                                    {le("showEmptyFields")}
                                </Checkbox>
                            )}
                        </div>
                    )}
                    <table className="EntryEditor-fields">
                        <tbody>
                            <tr>
                                <td>
                                    <div>{le("name")}</div>
                                </td>
                                <td>
                                    <Input //
                                        readOnly={readOnly}
                                        value={entry?.name}
                                        onChange={onNameChanged}
                                        ref={nameTextBoxRef}
                                    />
                                </td>
                            </tr>
                            {fields.map(field =>
                                field.key === "otpAuthKey" ? (
                                    <React.Fragment key={field.key}>
                                        <tr data-field={field.key}>
                                            <td>
                                                <div>{le("field_otpAuthKey")}</div>
                                            </td>
                                            <td>
                                                <div className="OTPAuth">
                                                    <Input //
                                                        value={getFieldValue(entry, field.key)}
                                                        onChange={e => onFieldChanged(field.key, e.target.value)}
                                                        className="OTPAuth-textBox"
                                                        readOnly={readOnly}
                                                        autoComplete="off"
                                                    />
                                                    {showQrViewButton && (
                                                        <Tooltip title={lu("displayQrCodeTitle")}>
                                                            <Button //
                                                                className="OTPAuth-button"
                                                                icon={<FontAwesomeIcon icon={faMagnifyingGlass} />}
                                                                disabled={displayQrCodeDisabled}
                                                                onClick={displayQrCodeClick}
                                                            />
                                                        </Tooltip>
                                                    )}
                                                    <Tooltip title={lu("readQrCodeTitle")}>
                                                        <Button //
                                                            className="OTPAuth-button"
                                                            icon={<FontAwesomeIcon icon={faQrcode} />}
                                                            disabled={readOnly}
                                                            onClick={readQrCodeClick}
                                                        />
                                                    </Tooltip>
                                                </div>
                                            </td>
                                        </tr>
                                        {entry?.otpAuthKey && (
                                            <tr>
                                                <td>
                                                    <div>{le("otpAuthKey")}</div>
                                                </td>
                                                <td>
                                                    <TwoFactorAuthCodeGeneratorStyled //
                                                        otpAuthUrl={entry?.otpAuthKey}
                                                        darkMode={darkMode}
                                                    />
                                                </td>
                                            </tr>
                                        )}
                                    </React.Fragment>
                                ) : (
                                    // A secret that is shown must not stay so when another entry is selected
                                    <tr key={`${entry?.id}-${field.key}`} data-field={field.key}>
                                        <td>
                                            <div>{le(`field_${field.key}`, field.key)}</div>
                                        </td>
                                        <td>
                                            <StyledPasswordTextBox
                                                hidePasswordTimeout={hidePasswordTimeout}
                                                readonly={readOnly}
                                                value={getFieldValue(entry, field.key)}
                                                onValueChanged={value => onFieldChanged(field.key, value)}
                                                secret={field.isSecret === true}
                                                multiline={
                                                    field.isMultiline || getFieldValue(entry, field.key).includes("\n")
                                                }
                                                showGeneratePassword={showGeneratePassword && field.key === "password"}
                                                showCopyButton={showCopyButton}
                                                ariaLabel={le(`field_${field.key}`, field.key)}
                                            />
                                        </td>
                                    </tr>
                                )
                            )}
                            {showSites && type === loginType && (!hidesEmpty || getSites(entry).length > 0) && (
                                <EntrySitesRow
                                    entry={entry}
                                    readOnly={readOnly}
                                    onAdded={onSiteAdded}
                                    onChanged={onSiteChanged}
                                />
                            )}
                            {getPasskeys(entry).length > 0 && (
                                <EntryPasskeysRow
                                    entry={entry}
                                    readOnly={readOnly}
                                    locale={locale}
                                    onRemoved={onPasskeyRemoved}
                                />
                            )}
                            {customFields.map(field => (
                                <CustomFieldRow
                                    key={`${entry?.id}-custom-${field.id}`}
                                    field={field}
                                    readOnly={readOnly}
                                    hidePasswordTimeout={hidePasswordTimeout}
                                    showGeneratePassword={showGeneratePassword}
                                    showCopyButton={showCopyButton}
                                    onChanged={onCustomFieldChanged}
                                />
                            ))}
                            {!readOnly && (
                                <tr>
                                    <td />
                                    <td>
                                        <Button icon={<FontAwesomeIcon icon={faPlus} />} onClick={onAddFieldClick}>
                                            {le("addField")}
                                        </Button>
                                    </td>
                                </tr>
                            )}
                            {(!hidesEmpty || tags) && (
                                <tr>
                                    <td>
                                        <div>{le("tags")}</div>
                                    </td>
                                    <td>
                                        <TagBox //
                                            dataSource={allTags}
                                            readOnly={readOnly}
                                            value={tags}
                                            onChange={onTagsValueChanged}
                                        />
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                    {(!hidesEmpty || entry?.notes) && (
                        <>
                            <div className="Notes-labelArea">
                                <div className={classNames("Label-center")}>{le("notes")}</div>
                                {!readOnly && (useHtmlOnNotes ?? false) === false && (
                                    <Checkbox //
                                        onChange={onUseMarkdownChanged}
                                        checked={entry?.useMarkdown ?? defaultUseMarkdown ?? false}
                                        className="Label-center"
                                    >
                                        {le("useMarkdown")}
                                    </Checkbox>
                                )}
                                {!readOnly && (useHtmlOnNotes ?? false) === false && (
                                    <Checkbox //
                                        onChange={onMonospacedFontChanged}
                                        checked={entry?.useMonospacedFont ?? defaultUseMonospacedFont ?? false}
                                        className="Label-center"
                                    >
                                        {le("monoSpacedFont")}
                                    </Checkbox>
                                )}
                                {!readOnly && (
                                    <Button icon={<FontAwesomeIcon icon={faPen} />} onClick={editNotesClick} />
                                )}
                            </div>
                            <EntryNotesEditorStyled //
                                entry={entry}
                                onNotesChanged={setMarkDown}
                                defaultUseMarkdown={entry?.useMarkdown ?? defaultUseMarkdown}
                                defaultUseMonospacedFont={monoSpacedFont}
                                imagePasteEnabled={
                                    !(qrCodeVisible && !hideQrAuthPopup) && !qrCodePopupVisible && !noteEditorOpen
                                }
                                readOnly={readOnly}
                                defaultUseHtml={useHtmlOnNotes}
                                locale={locale}
                            />
                        </>
                    )}
                    <QrCodeInputPopupStyled //
                        visible={qrCodeVisible && !hideQrAuthPopup && visible}
                        onClose={qrCodePopupClose}
                    />
                    <DisplayQrCodePopupStyled //
                        visible={qrCodePopupVisible && visible}
                        onClose={qrCodePopupDisplayClose}
                        qrUrl={entry?.otpAuthKey}
                    />
                    <StyledAEntryNotesEditorPopup
                        visible={noteEditorOpen && visible}
                        entry={entry}
                        defaultUseMarkdown={entry?.useMarkdown ?? defaultUseMarkdown}
                        defaultUseMonospacedFont={monoSpacedFont}
                        defaultUseHtml={useHtmlOnNotes}
                        imagePasteEnabled={
                            !(qrCodeVisible && !hideQrAuthPopup) && !qrCodePopupVisible && noteEditorOpen
                        }
                        onClose={onNotesEditorClose}
                        locale={locale}
                    />
                </div>
            )}
        </>
    );
};

const StyledEntryEditor = styled(EntryEditor)`
    display: flex;
    flex-direction: column;
    min-height: 0;
    background-color: ${props => (props.darkMode ? darkModeMenuBackground : lightModeMenuBackground)};
    .EntryEditor-header {
        display: flex;
        justify-content: space-between;
        gap: 10px;
        margin-bottom: 4px;
    }
    .EntryEditor-type {
        font-weight: bold;
        overflow-wrap: anywhere;
    }
    .EntryEditor-showEmpty {
        flex-shrink: 0;
    }
    .EntryEditor-fields {
        width: 100%;
    }
    .EntryEditor-fields > tbody > tr > td:first-child {
        width: 30%;
        overflow-wrap: anywhere;
    }
    .CustomField {
        display: flex;
        align-items: flex-start;
        gap: 6px;
    }
    .EntryPasskeys-passkey,
    .EntrySites-site {
        display: flex;
        align-items: center;
        gap: 6px;
        margin-bottom: 4px;
        overflow-wrap: anywhere;
    }
    .EntrySites-site .ant-input {
        flex: 1;
        min-width: 0;
    }
    .EntrySites-buttons {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }
    .CustomField-value {
        flex: 1;
        min-width: 0;
    }
    .Label-center {
        display: flex;
        flex-wrap: wrap;
        align-content: center;
    }
    .Notes-labelArea {
        margin-right: 3px;
        display: flex;
        flex-direction: row;
        justify-content: space-between;
    }
    .OTPAuth {
        display: flex;
        flex-direction: row;
    }
    .OTPAuth-textBox {
        width: 100%;
        margin-right: 6px;
    }
    .OTPAuth-button {
        margin-right: 6px;
    }
`;

export { StyledEntryEditor };
