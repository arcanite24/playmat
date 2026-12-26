## HTTPS with MKCERT + Nginx

This will teach you to use MKCert with nginx for https

Requirements:
- Playmat stack down (docker compose down)
- [MKCERT](https://github.com/FiloSottile/mkcert) installed on the host. 

With those requriments met, first you run the mkcert command:

```
# Creates and install the CA locally 
$ mkcert -install
# Generates Certificate
$ mkcert localhost 127.0.0.1 $SERVER_IP_GOES_HERE
```

What is happening here:
- Creates and installs the CA locally so the host machine can access the https server without needing to manually trust the certificate
- Generate the certificate and its key for the LOCALHOST/Host Machine AND for the Host Machine IP (so you can use this cert from other machines on the same network, but you need to trust you cert on said machines prior to using the site)

Now for setting up nginx, it's quite the simple task, just copy the following snippet and paste it right after the backup service (or the updater service if you have it enabled)

```
  nginx:
    image: nginx:latest
    ports:
      - 80:80
      - 43:443
    # Configuration and Certificate files
    # Do not alter
    volumes:
      - ./nginx.conf:/etc/nginx/nginx.conf:ro
      - PATH/TO/YOUR/CERTIFICATES/FOLDER:/etc/nginx/certs:ro
    depends_on:
      web:
        condition: service_healthy # So the nginx container doesn't crash before the frontend starts up
```
And finally the `nginx.conf` file from `nginx.conf.sample`, copy it from `ops/web/` and put into right besides the docker compse file so it can be read by the nginx container and change it to your liking

If everything was done right, now just access the 43 (or any other port you've chosen) and et voilá, Playmat is now running on https with a trusted cert from your own certificate authority.
