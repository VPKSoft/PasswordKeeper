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

import { faAlignLeft, faKey, faTrashCan } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";
import { Button, Input, Tooltip } from "antd";
import * as React from "react";
import { useLocalize } from "../../I18n";
import type { CustomField } from "../../types/PasswordEntry";
import { StyledPasswordTextBox } from "../reusable/inputs/PasswordTextBox";

/**
 * The props for the {@link CustomFieldRow} component.
 */
type CustomFieldRowProps = {
    /** The field to display or edit. */
    field: CustomField;
    /** A value indicating whether the field can't be changed. */
    readOnly: boolean;
    /** The time in seconds after which a secret is hidden again. */
    hidePasswordTimeout?: number;
    /** A value indicating whether the button for generating a password is visible for a secret. */
    showGeneratePassword?: boolean;
    /** A value indicating whether the button for copying the value is visible. */
    showCopyButton?: boolean;
    /** Occurs when the field has been changed. There are no changes if the user removed the field. */
    onChanged: (id: number, changes?: Partial<CustomField>) => void;
};

/**
 * A table row for a field that the user has added to an entry.
 * @param param0 The component props: {@link CustomFieldRowProps}.
 * @returns A component.
 */
const CustomFieldRow = ({
    field,
    readOnly,
    hidePasswordTimeout,
    showGeneratePassword,
    showCopyButton,
    onChanged,
}: CustomFieldRowProps) => {
    const le = useLocalize("entries");
    const { id, name, value, isSecret = false } = field;
    // One line can't show the line breaks, and editing it would remove them
    const hasLines = value.includes("\n");
    const isMultiline = field.isMultiline === true || hasLines;

    return (
        <tr data-field="custom">
            <td>
                {readOnly ? (
                    <div>{name || le("unnamedField")}</div>
                ) : (
                    <Input
                        value={name}
                        onChange={e => onChanged(id, { name: e.target.value })}
                        placeholder={le("fieldName")}
                        aria-label={le("fieldName")}
                        autoComplete="off"
                    />
                )}
            </td>
            <td>
                <div className="CustomField">
                    <StyledPasswordTextBox
                        className="CustomField-value"
                        hidePasswordTimeout={hidePasswordTimeout}
                        readonly={readOnly}
                        value={value}
                        onValueChanged={newValue => onChanged(id, { value: newValue })}
                        secret={isSecret}
                        multiline={isMultiline}
                        showGeneratePassword={showGeneratePassword && isSecret && !isMultiline}
                        showCopyButton={showCopyButton}
                        ariaLabel={name || le("unnamedField")}
                    />
                    {!readOnly && (
                        <>
                            <Tooltip title={le("fieldSecret")}>
                                <Button
                                    type={isSecret ? "primary" : "default"}
                                    icon={<FontAwesomeIcon icon={faKey} />}
                                    onClick={() => onChanged(id, { isSecret: !isSecret })}
                                    aria-label={le("fieldSecret")}
                                    aria-pressed={isSecret}
                                />
                            </Tooltip>
                            <Tooltip title={le("fieldMultiline")}>
                                <Button
                                    type={isMultiline ? "primary" : "default"}
                                    icon={<FontAwesomeIcon icon={faAlignLeft} />}
                                    onClick={() => onChanged(id, { isMultiline: !isMultiline })}
                                    disabled={hasLines}
                                    aria-label={le("fieldMultiline")}
                                    aria-pressed={isMultiline}
                                />
                            </Tooltip>
                            <Tooltip title={le("removeField")}>
                                <Button
                                    icon={<FontAwesomeIcon icon={faTrashCan} />}
                                    onClick={() => onChanged(id)}
                                    aria-label={le("removeField")}
                                />
                            </Tooltip>
                        </>
                    )}
                </div>
            </td>
        </tr>
    );
};

export { CustomFieldRow };
