## Quickstart

This guide will show you how to quickly setup a playmat server.

First we need a few requirements to be met:
- Docker Engine
- Docker Compose
- MKCERT (if you want HTTPS, reffer to [MKCERT.md](./MKCERT.md))

With those requirements met, simply choose a place and create the stack folder

```
$ mkdir playmat

$ cd playmat
```

Now that you created the folder and is inside it, copy the following files to the :

- .env
- docker-compose.yml
- imgcache.conf.template

With those files inside the folder, now you might want to take a look inside the `.env` file and change some values according your needs, specially: `DOMAIN`, `XMAGE_AUTH`, `XMAGE_OWNER` and `XMAGE_ADMIN_PASSWORD`

The env file is very well documented, take a read before changing values you don't know too much.

Now to close it you just need to boot up the stack, so, make sure you're still inside the stack folder, if not `cd` into it

```
$ cd playmat
```

To start the stack just use

```
$ docker compose up -d
```

What this does:  
- Pulls the required images from the respective registries
- Boots up all containers
- Detachs the Standard Output (logging) from the current console session (you can view logs by using a docker frontend ( such asDocker Desktop or Dockhan) or using `docker compose logs` on the stack folder

WIth those steps followed, just go into your browser and access the stack with either localhost:80 or MACHINE_IP:80 (if you're accessing from another machine).

Have fun and enjoy.