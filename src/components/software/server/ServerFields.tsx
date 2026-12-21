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

import { Alert, Form, Input } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import { type Invitation, minPasswordLength, userNamePattern } from "../../../utilities/app/Server";
import { StyledPasswordTextBox } from "../../reusable/inputs/PasswordTextBox";

/**
 * The props for a field that can have the focus.
 */
type FieldProps = {
    /** A value indicating whether the field gets the focus when it is displayed. */
    autoFocus?: boolean;
};

/**
 * A field for the address of the server.
 * @param param0 The component props: {@link FieldProps}.
 * @returns A component.
 */
const ServerField = ({ autoFocus }: FieldProps) => {
    const ls = useLocalize("server");
    return (
        <Form.Item name="server" label={ls("server")} rules={[{ required: true, message: ls("required") }]}>
            <Input placeholder="https://" autoFocus={autoFocus} />
        </Form.Item>
    );
};

/**
 * The fields for the user name, and for the display name when a user is created.
 * @param param0 The component props.
 * @returns A component.
 */
const UserNameFields = ({ withDisplayName }: { withDisplayName?: boolean }) => {
    const ls = useLocalize("server");
    return (
        <>
            <Form.Item
                name="userName"
                label={ls("userName")}
                rules={[
                    { required: true, message: ls("required") },
                    { pattern: userNamePattern, transform: value => value?.trim(), message: ls("userNameRules") },
                ]}
            >
                <Input autoComplete="off" />
            </Form.Item>
            {withDisplayName && (
                <Form.Item
                    name="displayName"
                    label={ls("displayName")}
                    rules={[{ required: true, whitespace: true, max: 100, message: ls("required") }]}
                >
                    <Input autoComplete="off" />
                </Form.Item>
            )}
        </>
    );
};

/**
 * A field for the current master password.
 * @param param0 The component props: {@link FieldProps}.
 * @returns A component.
 */
const PasswordField = ({ autoFocus }: FieldProps) => {
    const ls = useLocalize("server");
    return (
        <Form.Item name="password" label={ls("masterPassword")} rules={[{ required: true, message: ls("required") }]}>
            <Input.Password autoComplete="off" autoFocus={autoFocus} />
        </Form.Item>
    );
};

/**
 * The fields for a new master password.
 * @returns A component.
 */
const NewPasswordFields = () => {
    const ls = useLocalize("server");
    return (
        <>
            <Form.Item
                name="newPassword"
                label={ls("newMasterPassword")}
                extra={ls("newMasterPasswordHint")}
                rules={[
                    { required: true, message: ls("required") },
                    {
                        min: minPasswordLength,
                        message: ls("error_password_too_short"),
                    },
                ]}
            >
                <Input.Password autoComplete="new-password" />
            </Form.Item>
            <Form.Item
                name="newPasswordAgain"
                label={ls("newMasterPasswordAgain")}
                dependencies={["newPassword"]}
                rules={[
                    { required: true, message: ls("required") },
                    ({ getFieldValue }) => ({
                        validator: (_, value) =>
                            !value || value === getFieldValue("newPassword")
                                ? Promise.resolve()
                                : Promise.reject(new Error(ls("passwordsDiffer"))),
                    }),
                ]}
            >
                <Input.Password autoComplete="new-password" />
            </Form.Item>
        </>
    );
};

/**
 * Displays the error of the latest action, if any.
 * @param param0 The component props.
 * @returns A component.
 */
const ServerErrorText = ({ error }: { error: string | undefined }) =>
    error ? <Alert type="error" message={error} showIcon /> : null;

/**
 * Displays a new invitation for copying.
 * @param param0 The component props.
 * @returns A component.
 */
const InvitationText = ({ invitation, locale }: { invitation: Invitation; locale: string }) => {
    const ls = useLocalize("server");
    const expiresAt = formatTime(invitation.expiresAt, locale);
    return (
        <Alert
            type="success"
            message={ls("invitationCreated")}
            description={
                <>
                    <p>{ls("invitationCreatedHint", undefined, { expiresAt }, false)}</p>
                    <StyledPasswordTextBox value={invitation.text} readonly initialShowPassword showCopyButton />
                </>
            }
        />
    );
};

/**
 * Formats a time from the server in the local time zone.
 * @param time The time in ISO 8601 format.
 * @param locale The locale code.
 * @returns The date and the time.
 */
const formatTime = (time: string, locale: string) =>
    new Date(time).toLocaleString(locale, { dateStyle: "short", timeStyle: "short" });

export { InvitationText, NewPasswordFields, PasswordField, ServerErrorText, ServerField, UserNameFields, formatTime };
