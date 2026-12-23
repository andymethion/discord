# Roadmap

Encryption rules:

- Direct conversations: end-to-end encrypted, mandatory.
- Group conversations: end-to-end encrypted, mandatory.
- Servers: the mode is chosen by the creator at creation, end-to-end
  encrypted by default, unencrypted only on an explicit choice, then fixed.

1. Project foundations
   1a. Repository layout: server, client, and shared core crates
   1b. Development services with Podman: Postgres, Valkey, ScyllaDB, Garage
   1c. Local server configuration through environment variables
   1d. Server health endpoint, with its test
   1e. Minimal GPUI window for the client
   1f. Client-to-server connection check at startup
   1g. Documentation for the full local startup

2. Accounts, sessions, and devices
   2a. User schema in Postgres
   2b. Secure password hashing
   2c. User registration service
   2d. Sign-in and session service
   2e. Registration and sign-in API
   2f. Sign-in and registration screens in the client
   2g. Persistent session storage in the client
   2h. Device and public-key schema in Postgres
   2i. Private-key generation and secure storage in the client
   2j. Recovery phrase to restore access on a new device
   2k. Adding a new device to existing conversations
   2l. Device list and revocation in settings

3. Servers, channels, and members
   3a. Server schema in Postgres, with its fixed encryption mode
   3b. Channel schema in Postgres
   3c. Member and simple-role schema in Postgres
   3d. Server creation service, encrypted by default
   3e. Text channel creation service
   3f. Joining a server by invitation
   3g. Servers, channels, and members API
   3h. Server creation screen in the client, with the mode choice
   3i. Server and channel lists in the client
   3j. Channel creation screen in the client

4. Messages in unencrypted channels, in real time
   4a. Message schema in ScyllaDB, grouped by channel
   4b. Send-message service, with permissions checked in Postgres
   4c. Paginated message-history service for a channel
   4d. Send and history API for messages
   4e. Real-time message fan-out over WebSocket and Valkey
   4f. Member presence and typing indicators through Valkey
   4g. Virtualized message list in the client
   4h. Message composer and sending in the client
   4i. Real-time message reception in the client
   4j. Edit-message service and API
   4k. Delete-message service and API
   4l. Editing and deleting messages in the client

5. End-to-end encrypted direct conversations
   5a. Validate the encryption protocol for direct conversations
   5b. Publish the device keys needed to establish a session
   5c. Establish an encrypted session between two devices
   5d. Message encryption and decryption in the client
   5e. Send and receive encrypted direct messages stored in ScyllaDB
   5f. Direct conversation screen in the client
   5g. Synchronize keys to a second device for the same user

6. End-to-end encrypted group conversations
   6a. Group conversation and participant schema in Postgres
   6b. Create a group conversation with its first members
   6c. Add and remove members in the encrypted group
   6d. Send and receive encrypted group messages
   6e. Group conversation screen in the client

7. Encrypted server channels
   7a. Per-channel encrypted groups for servers in encrypted mode
   7b. Create a channel in an encrypted server, with its encrypted group
   7c. Keep channel members in sync with the encrypted group
   7d. Send and receive messages in an encrypted channel
   7e. New channel members get future messages, not the history
   7f. Encrypted channel screen in the client, with the encryption indicator

8. Attachments
   8a. File metadata schema in Postgres
   8b. Upload files directly to Garage for unencrypted channels
   8c. Receive and display images in the client
   8d. Encrypt files in the client before uploading them to Garage
   8e. Generate image thumbnails in the client
   8f. Attachments in direct, group, and encrypted channel conversations

9. Reading, notifications, reactions, and replies
   9a. Read positions for channels and conversations in Postgres
   9b. Real-time unread counters
   9c. Desktop system notifications for unread messages
   9d. Reaction schema and service
   9e. Add and display reactions in the client
   9f. Reply to a message, with quote display in the client

10. Advanced server organization
    10a. Channel categories
    10b. Private channels based on permissions
    10c. Fine-grained roles and per-channel permissions
    10d. Threads inside channels
    10e. Forums with topics and tags

11. Search
    11a. Search index for unencrypted channels, fed by messages
    11b. Search API within a server
    11c. Search screen in the client, for unencrypted channels
    11d. Local search in downloaded encrypted conversations

12. Voice and video
    12a. Choose and run a local WebRTC media server
    12b. Voice channel signaling: join, leave, and who is present
    12c. Incoming and outgoing audio in the client
    12d. Webcam and screen sharing in the client
    12e. End-to-end encryption for group calls

13. Backup, installation, and distribution
    13a. Local backup for Postgres, ScyllaDB, and Garage
    13b. Full restore tested on a fresh instance
    13c. Guide to installing a local instance with Podman
    13d. Linux client package
    13e. Windows client package
    13f. macOS client package
