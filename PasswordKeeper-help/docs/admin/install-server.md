---
sidebar_position: 1
---

# Install the server

All users of a group, such as a family or a company, use the same server. The admin takes care of it and of the users, but never sees any passwords.

You need a computer that is always on, such as a small home server or a rented one, and about half an hour. The easiest way is [Docker](https://www.docker.com), which also installs the database. To install without it, see the [instructions of the server](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/README.md#install-without-docker).

## 1. Choose who can connect

| Who connects | Option on Linux and macOS | Option on Windows | Address of the server |
| --- | --- | --- | --- |
| Only the same computer, for trying it | | | `https://localhost:8443` |
| Computers in your own network | `--network` | `-Network` | The name or the IP address of the computer, such as `https://nas:8443` or `https://192.168.1.20:8443` |
| Computers from the internet | `--domain passwords.example.com` | `-Domain passwords.example.com` | `https://passwords.example.com` |

- **In your own network,** give the computer a fixed IP address or a name that doesn't change. The address is in every invitation and on every device. If the computer has a firewall, allow the port 8443 (TCP).
- **From the internet,** you need a domain name of your own that leads to the computer, and the ports 80 and 443 must be open from the internet. The server gets its certificate by itself.

The connections are always encrypted.

## 2. Install and start

1. Install [Docker](https://docs.docker.com/get-started/get-docker/) and [Git](https://git-scm.com/downloads), and start Docker.
2. Get the code of the version, and go to its `server` folder:

   ```sh
   git clone --branch app-v1.3.0 https://github.com/VPKSoft/PasswordKeeper.git
   cd PasswordKeeper/server
   ```

3. Start the server with the option you chose. For example, for your own network:

   ```sh
   ./setup.sh --docker --network
   ```

   On Windows, in PowerShell:

   ```powershell
   powershell -ExecutionPolicy Bypass -File setup.ps1 -Docker -Network
   ```

The first time takes several minutes. The server then starts by itself also after the computer has been restarted, if Docker does. The option is remembered, so you don't need to give it again.

Keep the folder. It has the settings and, in `secrets`, the passwords of the database.

## 3. Find the two codes

The server writes two codes to its log:

```sh
docker compose logs server
```

| Text in the log | Code | What it is for |
| --- | --- | --- |
| `Create the account in the app with the setup code …` | **Setup code** | Creating the admin account, once. It changes each time the server starts, so use the latest one |
| `The app recognizes this server by the server code …` | **Server code** | Shows the app that this is your server, and not someone imitating it. It stays the same |

The server code isn't secret, but the users must get it from someone they trust. It is included in the invitations. A server with an address on the internet doesn't need it.

## 4. Create the admin account

1. [Install the app](../getting-started/installation.md) on your own computer, and select **Sign in**.
2. Select **Set up a new server**.
3. Give the address of the server. **Use the address the other users will use,** not `localhost`, as the app writes the same address in the invitations.
4. Give the setup code, a user name, a display name and a master password with at least 12 characters. Click **Continue**.
5. The app asks for the **server code**. Give it, and click **Continue** again.

   ![Setting up a new server](../img/setup.png)

6. Write down the recovery key and the account key, and give the end of the recovery key. See [Your keys](../getting-started/your-account.md#your-keys). If you lose both the master password and the recovery key of the admin, nobody can add users any more.

The admin account can't keep passwords. If you need them too, [invite yourself](users.md#invite-a-user) with another user name.

## 5. Take a backup of the key

The app recognizes the server by its key. If the key is lost, every user needs a new server code. Copy it once, and keep it secret:

```sh
docker compose cp server:/data/key/server.key server.key
```

Then set up the [daily backups](maintenance.md#backups), and [add the users](users.md).

## If it doesn't work

| Problem | What to do |
| --- | --- |
| The app says that the server doesn't answer | Check that `docker compose ps` shows the server as running, that the address begins with `https://` and has the port, and that a firewall doesn't block it. Other computers can connect only with `--network` or `--domain` |
| `unknown flag: --project-directory`, or the Compose plugin is missing | Docker is installed without its Compose plugin. With the packages of Ubuntu, run `sudo apt install docker-compose-v2 docker-buildx`. With the packages of Docker, run `sudo apt install docker-compose-plugin docker-buildx-plugin`. For others, see [Install Docker Compose](https://docs.docker.com/compose/install/) |
| Permission denied when connecting to Docker on Linux | Run the commands with `sudo` |
| The setup code is wrong | The server has been started again. Take the latest code from the log |
| The server code is not right | Copy it again from the log. If it is the same as the one you gave, something else answers at the address |
| Something else | Look at `docker compose logs`. It has no passwords |
