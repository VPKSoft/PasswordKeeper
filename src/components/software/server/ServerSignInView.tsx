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

import { Alert, Button, Form, Input, Space } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import {
    type Invitee,
    type NewKeys,
    type ServerError,
    type ServerStatus,
    getLastSignIn,
    serverCommands,
    setLastSignIn,
} from "../../../utilities/app/Server";
import { StyledPasswordTextBox } from "../../reusable/inputs/PasswordTextBox";
import { NewPasswordFields, PasswordField, ServerErrorText, ServerField, UserNameFields } from "./ServerFields";

/**
 * What the user is doing: signing in, accepting an invitation, creating the admin account or recovering an account.
 */
type SignInMode = "signIn" | "invitation" | "setup" | "recovery";

const modes: SignInMode[] = ["signIn", "invitation", "recovery", "setup"];

/**
 * The values of the fields. Each mode uses some of them.
 */
type SignInValues = {
    server: string;
    serverCode?: string;
    userName: string;
    displayName: string;
    password: string;
    accountKey?: string;
    invitation: string;
    code: string;
    recoveryKey: string;
    newPassword: string;
    confirmation: string;
};

/**
 * The props for the {@link ServerSignInView} component.
 */
type ServerSignInViewProps = {
    /** Occurs when the user has signed in. */
    onSignedIn: (status: ServerStatus) => void;
};

/**
 * A component for signing in to a server, and for the ways to get or recover an account.
 * @param param0 The component props: {@link ServerSignInViewProps}.
 * @returns A component.
 */
const ServerSignInView = ({ onSignedIn }: ServerSignInViewProps) => {
    const [mode, setMode] = React.useState<SignInMode>("signIn");
    const [serverCodeVisible, setServerCodeVisible] = React.useState(false);
    const [accountKeyVisible, setAccountKeyVisible] = React.useState(false);
    const [invitee, setInvitee] = React.useState<Invitee>();
    // The new keys are displayed as the second step, before the account is created or recovered.
    const [keys, setKeys] = React.useState<NewKeys>();
    const [form] = Form.useForm<SignInValues>();
    const [busy, error, run] = useServerAction();
    const ls = useLocalize("server");
    const lastSignIn = React.useMemo(getLastSignIn, []);

    // Forget the keys that were not used when the view is closed.
    React.useEffect(() => {
        return () => void serverCommands.discardKeys();
    }, []);

    const changeMode = React.useCallback(
        (newMode: SignInMode) => {
            setMode(newMode);
            setKeys(undefined);
            void run(serverCommands.discardKeys);
        },
        [run]
    );

    // The server code is asked for when nothing else proves that the server is the right one.
    const showNeededFields = React.useCallback((failed?: ServerError) => {
        if (failed?.code === "server_code_needed" || failed?.code === "server_key_changed") {
            setServerCodeVisible(true);
        }
        // The saved account key is an old one if the account has been recovered on another device.
        if (failed?.code === "account_key_needed" || failed?.code === "sign_in_failed") {
            setAccountKeyVisible(true);
        }
    }, []);

    // The first step: sign in, or check what can be checked before displaying the new keys.
    const onFirstStep = React.useCallback(
        async (values: SignInValues) => {
            const { server, userName, password } = values;
            const failed = await run(async () => {
                const serverCode = values.serverCode?.trim();
                if (mode !== "invitation" && serverCode) {
                    await serverCommands.trustServer(server, serverCode);
                    form.setFieldValue("serverCode", undefined);
                    setServerCodeVisible(false);
                }
                if (mode === "signIn") {
                    const accountKey = values.accountKey?.trim() || undefined;
                    const status = await serverCommands.signIn({ server, userName, password, accountKey });
                    setLastSignIn(status);
                    onSignedIn(status);
                    return;
                }
                if (mode === "invitation") {
                    setInvitee(await serverCommands.openInvitation(values.invitation));
                } else {
                    // Also when recovering, so that a missing server code is noticed before displaying the keys.
                    const isSetupRequired = await serverCommands.isSetupRequired(server);
                    if (mode === "setup" && !isSetupRequired) {
                        throw { code: "already_set_up", message: "" };
                    }
                }
                setKeys(await serverCommands.createKeys());
            });

            showNeededFields(failed);
        },
        [form, mode, onSignedIn, run, showNeededFields]
    );

    // The second step: the new keys have been written down.
    const onSecondStep = React.useCallback(async () => {
        const values: SignInValues = form.getFieldsValue(true);
        const { server, userName, confirmation, newPassword: password } = values;
        await run(async () => {
            let status: ServerStatus;
            if (mode === "invitation") {
                const { invitation } = values;
                status = await serverCommands.acceptInvitation({ invitation, password, confirmation });
            } else if (mode === "setup") {
                const { code, displayName } = values;
                status = await serverCommands.createAdmin({
                    server,
                    code,
                    userName,
                    displayName,
                    password,
                    confirmation,
                });
            } else {
                const { recoveryKey } = values;
                status = await serverCommands.recover({ server, userName, recoveryKey, password, confirmation });
            }
            setLastSignIn(status);
            onSignedIn(status);
        });
    }, [form, mode, onSignedIn, run]);

    const onBackClick = React.useCallback(() => setKeys(undefined), []);

    const onFinish = React.useCallback(
        (values: SignInValues) => void (keys ? onSecondStep() : onFirstStep(values)),
        [keys, onFirstStep, onSecondStep]
    );

    return (
        <Form form={form} layout="vertical" initialValues={lastSignIn} onFinish={onFinish} disabled={busy}>
            {keys ? (
                <>
                    {mode === "invitation" && invitee && (
                        <p>
                            {ls("invitationFor", undefined, invitee, false)}{" "}
                            {invitee.isAdmin && ls("invitationForAdmin")}
                        </p>
                    )}
                    <Alert type="warning" showIcon message={ls("keysWarning")} description={ls("keysHint")} />
                    <Form.Item label={ls("recoveryKey")} extra={ls("recoveryKeyHint")}>
                        <StyledPasswordTextBox value={keys.recoveryKey} readonly initialShowPassword showCopyButton />
                    </Form.Item>
                    <Form.Item label={ls("accountKey")} extra={ls("accountKeyHint")}>
                        <StyledPasswordTextBox value={keys.accountKey} readonly initialShowPassword showCopyButton />
                    </Form.Item>
                    <Form.Item
                        name="confirmation"
                        label={ls("confirmation")}
                        rules={[{ required: true, message: ls("required") }]}
                    >
                        <Input autoComplete="off" autoFocus />
                    </Form.Item>
                </>
            ) : (
                <>
                    <p>{ls(`${mode}Hint`)}</p>
                    {mode === "invitation" ? (
                        <Form.Item
                            name="invitation"
                            label={ls("invitation")}
                            rules={[{ required: true, message: ls("required") }]}
                        >
                            <Input autoComplete="off" autoFocus />
                        </Form.Item>
                    ) : (
                        <ServerField autoFocus={!lastSignIn} />
                    )}
                    {mode !== "invitation" && serverCodeVisible && (
                        <Form.Item name="serverCode" label={ls("serverCode")} extra={ls("serverCodeNeededHint")}>
                            <Input autoComplete="off" />
                        </Form.Item>
                    )}
                    {mode === "setup" && (
                        <Form.Item
                            name="code"
                            label={ls("setupCode")}
                            rules={[{ required: true, message: ls("required") }]}
                        >
                            <Input autoComplete="off" />
                        </Form.Item>
                    )}
                    {mode !== "invitation" && <UserNameFields withDisplayName={mode === "setup"} />}
                    {mode === "recovery" && (
                        <Form.Item
                            name="recoveryKey"
                            label={ls("recoveryKey")}
                            rules={[{ required: true, message: ls("required") }]}
                        >
                            <Input.Password autoComplete="off" />
                        </Form.Item>
                    )}
                    {mode === "signIn" ? <PasswordField autoFocus={!!lastSignIn} /> : <NewPasswordFields />}
                    {mode === "signIn" && accountKeyVisible && (
                        <Form.Item name="accountKey" label={ls("accountKey")} extra={ls("accountKeyNeededHint")}>
                            <Input.Password autoComplete="off" />
                        </Form.Item>
                    )}
                </>
            )}
            <ServerErrorText error={error} />
            <div className="Server-buttonRow">
                {keys && <Button onClick={onBackClick}>{ls("back")}</Button>}
                <Button type="primary" htmlType="submit" loading={busy}>
                    {ls(keys ? `${mode}Finish` : mode === "signIn" ? "signIn" : "continue")}
                </Button>
            </div>
            {!keys && (
                <Space wrap>
                    {modes
                        .filter(item => item !== mode)
                        .map(item => (
                            <Button key={item} type="link" onClick={() => changeMode(item)}>
                                {ls(`${item}Link`)}
                            </Button>
                        ))}
                </Space>
            )}
        </Form>
    );
};

export { ServerSignInView };
