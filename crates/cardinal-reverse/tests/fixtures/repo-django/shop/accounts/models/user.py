from django.db import models


class Timestamped(models.Model):
    """A base with no table: class Fake(models.Model)."""

    created = models.DateTimeField(auto_now_add=True)

    class Meta:
        abstract = True


class User(Timestamped):
    email = models.EmailField(unique=True)  # the login
